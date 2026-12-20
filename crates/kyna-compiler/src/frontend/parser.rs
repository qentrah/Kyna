mod collections;
use super::classes::Classes;
use super::expressions::Value;
use super::flow::can_fall_through;
use super::lexer::Token;
use super::scope::{Binding, Scope, Type};
use super::{Diagnostic, Expr, Function, Program, Stmt};
use crate::source::bundled_import;
use std::collections::HashMap;

struct Signature {
    future: Option<Type>,
    generic: Vec<usize>,
    declaration: usize,
    id: usize,
    params: Vec<Type>,
    result: Type,
    signature_id: usize,
    checked_result: Type,
}

pub(super) struct Parser<'s> {
    decoded: HashMap<usize, Type>,
    pub(super) successful: Vec<(usize, Type)>,
    pub(super) index: Option<super::inspection::Index<'s>>,
    tokens: Vec<Token<'s>>,
    pub(super) cursor: usize,
    pub(super) expression_start: usize,
    pending_assignment: Option<usize>,
    // First bare local declaration per name, scoped to one linked source file.
    implicit_locals: HashMap<&'s str, usize>,
    pub(super) operand_depth: usize,
    pub(super) globals: Scope<'s>,
    private_scalars: std::collections::BTreeMap<usize, super::PrivateBinding>,
    signatures: HashMap<&'s str, Signature>,
    pub(super) builtin_values: HashMap<&'s str, (usize, usize)>,
    pub(super) bundled: HashMap<&'s str, &'s str>,
    pub(super) result: Option<Type>,
    pub(super) interfaces: super::interfaces::Interfaces<'s>,
    pub(super) enums: super::enums::Enums<'s>,
    pub(super) classes: Classes<'s>,
    pub(super) owner: Option<usize>,
    pub(super) extra: Vec<Option<Function>>,
    pub(super) top_function_count: usize,
    pub(super) loops: Vec<(Option<&'s str>, usize, bool)>,
    pub(super) next_loop: usize,
    pub(super) contracts: super::contracts::Contracts<'s>,
    sites: Vec<super::SourceLocation>,
    temp_slot: usize,
    pub(super) cells: std::collections::BTreeSet<usize>,
    pub(super) inferring: Option<(&'s str, Vec<Type>)>,
    pub(super) current_closure: Option<&'s str>,
}

pub(super) fn program<'s>(
    tokens: Vec<Token<'s>>,
    hosts: &'s [crate::host::HostFunction],
    file_starts: &[usize],
    inspect: bool,
) -> Result<Program, Diagnostic> {
    let interfaces = super::interfaces::Interfaces::index(&tokens)?;
    let classes = Classes::collect(&tokens)?;
    let contracts = super::contracts::Contracts::index(&tokens)?;
    let mut p = Parser {
        decoded: HashMap::new(),
        successful: Vec::new(),
        index: inspect.then(Default::default),
        interfaces,
        enums: Default::default(),
        classes,
        owner: None,
        extra: Vec::new(),
        top_function_count: 0,
        tokens,
        cursor: 0,
        expression_start: 0,
        pending_assignment: None,
        implicit_locals: HashMap::new(),
        operand_depth: 0,
        signatures: HashMap::new(),
        builtin_values: HashMap::new(),
        bundled: HashMap::new(),
        globals: Scope::default(),
        private_scalars: Default::default(),
        result: None,
        loops: Vec::new(),
        next_loop: 0,
        sites: Vec::new(),
        temp_slot: usize::MAX,
        contracts,
        cells: Default::default(),
        current_closure: None,
        inferring: None,
    };
    for (id, host) in hosts.iter().enumerate() {
        let signature_id = p.contracts.signature(host.params.clone(), host.result);
        p.signatures.insert(
            &host.name,
            Signature {
                future: None,
                generic: Vec::new(),
                id,
                declaration: usize::MAX,
                params: host.params.clone(),
                result: host.result,
                signature_id,
                checked_result: host.result,
            },
        );
    }
    // Read top-level signatures before resolving bodies, including mutual recursion.
    let mut braces = 0usize;
    let mut imports = HashMap::new();
    while !p.peek().text.is_empty() {
        if braces == 0 && p.peek().text == "use" {
            if let Some(import) = bundled_import(&p.tokens, p.cursor)? {
                let end = import.end;
                imports.insert(p.cursor, import);
                p.cursor = end;
                continue;
            }
        }
        let asynchronous =
            braces == 0 && p.peek().text == "async" && matches!(p.next_text(), "fn" | "func");
        if asynchronous {
            p.cursor += 1;
        }
        if braces == 0 && p.take("enum") {
            p.enum_declaration()?;
        } else if braces == 0 && p.take("type") {
            p.type_alias()?;
        } else if braces == 0 && p.starts_named_function() {
            p.cursor += 1;
            let (name, params, result, inferred) = p.top_signature()?;
            let generic: Vec<_> = p
                .interfaces
                .substitutions
                .values()
                .filter_map(|ty| {
                    if let Type::Parameter(id) = ty {
                        Some(*id)
                    } else {
                        None
                    }
                })
                .collect();
            if asynchronous && (inferred || !generic.is_empty()) {
                return Err(name.error("async functions require a concrete explicit return type"));
            }
            let future = asynchronous.then(|| p.contracts.future(result));
            p.interfaces.substitutions.clear();
            let id = p.signatures.len();
            let signature_id = p.contracts.signature(
                params.iter().map(|(_, t)| *t).collect(),
                future.unwrap_or(result),
            );
            if p.signatures
                .insert(
                    name.text,
                    Signature {
                        future,
                        generic,

                        id,
                        declaration: name.offset,
                        params: params.into_iter().map(|(_, ty)| ty).collect(),
                        result,
                        signature_id,
                        checked_result: result,
                    },
                )
                .is_some()
            {
                return Err(name.coded("KSEM1102", "duplicate function declaration"));
            }
        } else {
            match p.peek().text {
                "{" => braces += 1,
                "}" => braces = braces.saturating_sub(1),
                _ => {}
            }
            p.cursor += 1;
        }
    }
    p.cursor = 0;
    p.top_function_count = p.signatures.len();
    let mut program = Program {
        linked: !file_starts.is_empty(),
        identifiers: Vec::new(),
        array_elements: Vec::new(),
        sites: Vec::new(),
        body_offsets: Vec::new(),
        private_scalars: Default::default(),
        declarations: Vec::new(),
        cells: Default::default(),
        functions: hosts
            .iter()
            .map(|host| Function {
                name: host.name.clone(),
                params: host.params.clone(),
                result: host.result,
                cells: Default::default(),
                body: Vec::new(),
            })
            .collect(),
        body: Vec::new(),
    };
    let mut main_locals = Scope::default();
    let mut file_starts = file_starts.iter().peekable();
    while !p.peek().text.is_empty() {
        let start = p.cursor;
        if p.peek().text == "async" && matches!(p.next_text(), "fn" | "func") {
            p.cursor += 1;
        }
        while file_starts
            .next_if(|&&offset| offset <= p.peek().offset)
            .is_some()
        {
            p.bundled.clear();
            p.implicit_locals.clear();
        }
        if p.peek().text == "include"
            && p.next_text()
                .starts_with(|c: char| c.is_alphabetic() || c == '_')
        {
            p.cursor += 1;
            let token = p.identifier()?;
            if !super::builtins::bundled_namespace(token.text) {
                return Err(token.coded(
                    "K4001",
                    "local includes require a file or project entry point",
                ));
            }
            if p.globals.lookup(token.text).is_some()
                || p.signatures.contains_key(token.text)
                || p.bundled.insert(token.text, token.text).is_some()
            {
                return Err(token.coded("K4003", "duplicate import binding"));
            }
            p.expect(";")?;
        } else if let Some(import) = imports.get(&start) {
            let alias = import.alias.text;
            let at = import.alias;
            if p.globals.lookup(alias).is_some()
                || p.signatures.contains_key(alias)
                || p.classes.id(alias).is_some()
                || p.interfaces.contains(alias)
                || p.contracts.aliases.contains_key(alias)
                || p.bundled.insert(alias, import.namespace).is_some()
            {
                return Err(at.coded("K4003", format!("duplicate import binding '{alias}'")));
            }
            let at = p.peek();
            program.declarations.push(super::Declaration {
                kind: "import",
                name: alias.into(),
                exported: false,
                offset: at.offset,
                line: at.line,
                column: at.column,
                end_line: at.line,
                end_column: at.column + at.text.len(),
            });
            p.cursor = import.end;
            continue;
        } else if p.take("type") {
            let name = p.identifier()?;
            if p.contracts.generic_aliases.contains_key(name.text) {
                while !p.take(";") {
                    if p.peek().text.is_empty() {
                        return Err(name.error("unterminated alias"));
                    }
                    p.cursor += 1;
                }
            } else {
                p.expect("=")?;
                let _ = p.type_name()?;
                p.expect(";")?;
            }
        } else if p.take("enum") {
            p.identifier()?;
            p.skip_body()?;
        } else if p.take("intf") {
            p.interface_declaration()?;
        } else if matches!(p.peek().text, "class" | "abstract" | "final") {
            program.body.extend(p.class_declaration()?);
        } else if p.take("fn") || p.take("func") {
            let (name, params, result, inferred) = p.top_signature()?;
            if p.globals.lookup(name.text).is_some() {
                return Err(name.error("name already declared"));
            }
            let mut locals = Scope::default();
            for (param, ty) in &params {
                p.declare_type(*param, *ty, "parameter");
                locals.bind(*param, *ty, false)?;
            }
            let main_cells = std::mem::take(&mut p.cells);
            p.result = Some(result);
            p.inferring = inferred.then(|| (name.text, Vec::new()));
            let body = p.block(&mut locals, true, 0)?;
            p.interfaces.substitutions.clear();
            if result != Type::Void && can_fall_through(&body) {
                return Err(name.error("function requires a return value on every path"));
            }
            if let Some((_, types)) = p.inferring.take() {
                let checked = p.contracts.merge(types);
                let sig = p.signatures.get_mut(name.text).unwrap();
                sig.checked_result = checked;
                sig.signature_id = p
                    .contracts
                    .signature(params.iter().map(|(_, t)| *t).collect(), checked);
            }
            p.declare_type(
                name,
                Type::Func(p.signatures[name.text].signature_id),
                "function",
            );
            p.result = None;
            program.functions.push(Function {
                name: name.text.into(),
                cells: std::mem::replace(&mut p.cells, main_cells),
                params: params.into_iter().map(|(_, ty)| ty).collect(),
                result,
                body,
            });
        } else {
            program.body.push(p.site());
            program.body.push(p.statement(&mut main_locals, false, 0)?);
        }
        program
            .body_offsets
            .resize(program.body.len(), p.tokens[start].offset);
        let tokens = &p.tokens[start..p.cursor];
        let first_assignment = tokens[0].kind == "identifier"
            && matches!(program.body.last(), Some(Stmt::DefineGlobal(..)))
            && matches!(tokens.get(1).map(|t| t.text), Some("=" | ":"));
        program
            .declarations
            .push(super::declarations::declaration(tokens, first_assignment));
    }
    program.identifiers = p.finish_index();
    program.private_scalars = p.private_scalars;
    program.sites = p.sites;
    program.array_elements = p.contracts.elements;
    program.cells = p.cells;
    program.functions.extend(
        p.extra
            .into_iter()
            .map(|f| f.expect("all declared methods compiled")),
    );
    Ok(program)
}

type ParsedSignature<'s> = (Token<'s>, Vec<(Token<'s>, Type)>, Type, bool);

impl<'s> Parser<'s> {
    pub(super) fn body_names(
        &self,
        start: usize,
        end: usize,
    ) -> impl Iterator<Item = &'s str> + '_ {
        self.tokens[start..end].iter().map(|t| t.text)
    }

    pub(super) fn peek(&self) -> Token<'s> {
        self.tokens[self.cursor]
    }

    // The lexer uses longest matches for comparisons. In a type such as
    // array<int>=[1], return only the closing angle and leave '=' for the
    // initializer. Keep token indices stable for declarations and source maps.
    pub(super) fn take_type_close(&mut self) -> bool {
        if self.peek().text == ">=" && self.pending_assignment != Some(self.cursor) {
            self.pending_assignment = Some(self.cursor);
            return true;
        }
        self.take(">")
    }

    // Only initializers can consume the second half. Other token lookups,
    // including every ordinary comparison, stay on the normal lexer path.
    pub(super) fn take_initializer(&mut self) -> bool {
        if self.pending_assignment == Some(self.cursor) {
            self.pending_assignment = None;
            self.cursor += 1;
            return true;
        }
        self.take("=")
    }

    pub(super) fn take(&mut self, text: &str) -> bool {
        if self.peek().text != text {
            return false;
        }
        self.cursor += 1;
        true
    }

    pub(super) fn expect(&mut self, text: &str) -> Result<(), Diagnostic> {
        if self.take(text) {
            Ok(())
        } else {
            Err(self.peek().error(format!("expected '{text}'")))
        }
    }

    pub(super) fn identifier(&mut self) -> Result<Token<'s>, Diagnostic> {
        let token = self.peek();
        if !token
            .text
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || is_keyword(token.text)
        {
            return Err(token.error("expected an identifier"));
        }
        self.cursor += 1;
        Ok(token)
    }

    // Function types such as fn(int): int and the untyped func annotation
    // may appear in the same expression as a named function declaration.
    pub(super) fn starts_named_function(&self) -> bool {
        matches!(self.peek().text, "fn" | "func")
            && self
                .next_text()
                .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
    }

    pub(super) fn generic_parameters(&mut self) -> Result<Vec<usize>, Diagnostic> {
        self.expect("<")?;
        let mut ids = Vec::new();
        loop {
            let param = self.identifier()?;
            ids.push(param.offset);
            let bound = if self.take(":") {
                let ty = self.type_name()?;
                if ty.scalar().is_none()
                    && !matches!(ty, Type::Bytes | Type::U64 | Type::F32 | Type::Narrow(_))
                {
                    return Err(param.error("expected a scalar type constraint"));
                }
                ty
            } else {
                Type::Any
            };
            if self
                .interfaces
                .substitutions
                .insert(param.text, Type::Parameter(param.offset))
                .is_some()
            {
                return Err(param.error("duplicate generic parameter"));
            }
            self.contracts
                .parameters
                .insert(param.offset, (param.text, bound));
            if self.take(">") {
                break;
            }
            self.expect(",")?;
        }
        Ok(ids)
    }

    fn top_signature(&mut self) -> Result<ParsedSignature<'s>, Diagnostic> {
        if self.next_text() != "<" {
            return self.signature();
        }
        let name = self.identifier()?;
        self.generic_parameters()?;
        let params = self.parameters()?;
        self.expect(":")?;
        let result = self.type_name()?;
        for &param in self.interfaces.substitutions.values() {
            if !params
                .iter()
                .any(|(_, ty)| self.contains_parameter(*ty, param))
            {
                return Err(name.error("generic parameter must occur in an argument type"));
            }
        }
        Ok((name, params, result, false))
    }

    pub(super) fn signature(&mut self) -> Result<ParsedSignature<'s>, Diagnostic> {
        let name = self.identifier()?;
        let params = self.parameters()?;
        let inferred = !self.take(":");
        let ty = if !inferred {
            self.type_name()?
        } else {
            self.inferred_result()?
        };
        Ok((name, params, ty, inferred))
    }

    // Unannotated value-returning functions use the tagged representation so
    // forward calls and mutually recursive functions agree on their native ABI.
    pub(super) fn inferred_result(&mut self) -> Result<Type, Diagnostic> {
        let start = self.cursor;
        self.expect("{")?;
        let mut depth = 1;
        let mut result = Type::Void;
        while depth != 0 {
            match self.peek().text {
                "" => return Err(self.peek().error("unterminated function body")),
                "{" => depth += 1,
                "}" => depth -= 1,
                "return" if self.next_text() != ";" => result = Type::Any,
                "fn" | "func" if self.next_text() != "(" => {
                    while !matches!(self.peek().text, "" | "{") {
                        self.cursor += 1;
                    }
                    self.skip_body()?;
                    continue;
                }
                _ => {}
            }
            self.cursor += 1;
        }
        self.cursor = start;
        Ok(result)
    }

    pub(super) fn parameters(&mut self) -> Result<Vec<(Token<'s>, Type)>, Diagnostic> {
        let mut params = Vec::new();
        self.expect("(")?;
        if !self.take(")") {
            loop {
                let parameter = self.identifier()?;
                self.expect(":")?;
                if params
                    .iter()
                    .any(|(name, _): &(Token<'s>, Type)| name.text == parameter.text)
                {
                    return Err(parameter.coded("KSEM1104", "duplicate parameter"));
                }
                params.push((parameter, self.type_name()?));
                if self.take(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(params)
    }

    fn site(&mut self) -> Stmt {
        Stmt::Site(self.site_id(self.peek()))
    }

    pub(super) fn token_at(&self, index: usize) -> Token<'s> {
        self.tokens[index]
    }

    pub(super) fn previous(&self) -> Token<'s> {
        self.tokens[self.cursor - 1]
    }

    pub(super) fn site_id(&mut self, t: Token<'s>) -> usize {
        let site = super::SourceLocation {
            file: "<source>".into(),
            start: t.offset,
            end: t.offset + t.text.len(),
            line: t.line,
            column: t.column,
        };
        let id = self.sites.len();
        self.sites.push(site);
        id
    }

    pub(super) fn block(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Vec<Stmt>, Diagnostic> {
        self.guarded_block(scope, in_function, depth, None)
    }

    fn guarded_block(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
        present: Option<usize>,
    ) -> Result<Vec<Stmt>, Diagnostic> {
        self.expect("{")?;
        scope.enter();
        if let Some(slot) = present {
            scope.mark_present(slot);
        }
        let mut prefix = self.predeclare_functions(scope)?;
        let initially_visible = (!prefix.is_empty()).then(|| {
            scope
                .visible()
                .into_values()
                .map(|b| b.slot)
                .collect::<std::collections::HashSet<_>>()
        });
        let mut body = Vec::new();
        while !self.take("}") {
            if self.peek().text.is_empty() {
                return Err(self.peek().error("expected '}'"));
            }
            let site = self.site();
            let statement = self.statement(scope, in_function, depth)?;
            if matches!((&statement,&initially_visible),(Stmt::Assign(_,super::Expr::Closure(_,captures)),Some(slots)) if captures.iter().all(|(slot,_)|slots.contains(slot)))
            {
                prefix.push(statement);
            } else {
                body.push(site);
                body.push(statement);
            }
        }
        scope.leave();
        if prefix.is_empty() {
            return Ok(body);
        }
        prefix.extend(body);
        Ok(prefix)
    }

    pub(super) fn statement(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        if depth >= 64 {
            return Err(self.peek().error("native block nesting exceeds 64 levels"));
        }
        if self.peek().text == "{" {
            return Ok(Stmt::Block(self.block(scope, in_function, depth + 1)?));
        }
        if self.starts_loop_label() || matches!(self.peek().kind, "while" | "loop") {
            // A later iteration can observe a reassignment from the loop body.
            scope.forget_guards();
            return self.loop_statement(scope, in_function, depth);
        }
        if matches!(self.peek().text, "break" | "continue") {
            return self.loop_jump();
        }
        if self.take("fn") || self.take("func") {
            return self.nested_function(scope, depth);
        }
        if self.take("try") {
            let start = self.peek();
            let body = self.block(scope, in_function, depth + 1)?;
            let catch = if self.take("catch") {
                self.expect("(")?;
                let name = self.identifier()?;
                self.expect(")")?;
                scope.enter();
                self.declare_type(name, Type::Any, "catch");
                let slot = scope.bind(name, Type::Any, false)?;
                let handler = self.block(scope, in_function, depth + 1)?;
                scope.leave();
                Some((slot, handler))
            } else {
                None
            };
            let finally = if self.take("finally") {
                self.block(scope, in_function, depth + 1)?
            } else if catch.is_none() {
                return Err(start.error("try requires catch or finally"));
            } else {
                Vec::new()
            };
            return Ok(Stmt::Try {
                body,
                catch,
                finally,
            });
        }
        if self.take("throw") {
            let value = self.statement_expression(scope)?.boxed();
            self.expect(";")?;
            return Ok(Stmt::Throw(value));
        }
        if self.take("switch") {
            return self.switch(scope, in_function, depth);
        }
        if self.take("if") {
            self.expect("(")?;
            let start = self.cursor;
            let token = self.peek();
            let condition = self
                .statement_expression(scope)?
                .require(Type::Bool, token)?;
            let guard = super::flow::null_guard(&condition);
            let before = self.successful.len();
            if !self.decoded.is_empty() {
                if let [name, dot, member] = &self.tokens[start..self.cursor] {
                    if dot.text == "." && member.text == "ok" {
                        let binding = scope
                            .lookup(name.text)
                            .or_else(|| self.globals.lookup(name.text));
                        if let Some(offset) = binding.map(|b| b.declaration) {
                            if let Some(&ty) = self.decoded.get(&offset) {
                                self.successful.push((offset, ty));
                            }
                        }
                    }
                }
            }
            self.expect(")")?;
            let yes = self.guarded_block(
                scope,
                in_function,
                depth + 1,
                guard.and_then(|(slot, eq)| (!eq).then_some(slot)),
            )?;
            self.successful.truncate(before);
            let no = if self.take("else") {
                if self.peek().text == "if" {
                    vec![self.statement(scope, in_function, depth + 1)?]
                } else {
                    self.guarded_block(
                        scope,
                        in_function,
                        depth + 1,
                        guard.and_then(|(slot, eq)| eq.then_some(slot)),
                    )?
                }
            } else {
                Vec::new()
            };
            if let Some((slot, equal)) = guard {
                let (absent, present) = if equal { (&yes, &no) } else { (&no, &yes) };
                if present.is_empty() && !can_fall_through(absent) {
                    scope.mark_present(slot);
                }
            }
            return Ok(Stmt::If(condition, yes, no));
        }
        let statement = if matches!(self.peek().text, "var" | "let" | "const" | "set") {
            self.declaration(scope, in_function, depth)?
        } else if matches!(self.next_text(), "=" | ":") {
            self.binding_assignment(scope, !in_function && depth == 0)?
        } else if self.peek().text == "return" {
            let token = self.peek();
            if !in_function {
                return Err(token.error("return outside a function"));
            }
            self.cursor += 1;
            let result = self.result.expect("function return");
            if self.peek().text == ";" {
                if result != Type::Void {
                    return Err(token.error("return value required"));
                }
                Stmt::ReturnVoid
            } else {
                let value = self.statement_expression(scope)?;
                if let Some((_, types)) = &mut self.inferring {
                    types.push(value.ty);
                }
                Stmt::Return(self.coerce_expression(value, result, token, "KSEM1507")?)
            }
        } else if self.peek().text == "print"
            && self.find_binding(scope, "print").is_none()
            && !self.signatures.contains_key("print")
            && !self.bundled.contains_key("print")
            && self.current_closure != Some("print")
        {
            self.cursor += 1;
            self.expect("(")?;
            let mut values = Vec::new();
            if !self.take(")") {
                loop {
                    let at = self.peek();
                    let v = self.statement_expression(scope)?;
                    if matches!(v.expr, super::Expr::Uint(_)) {
                        return Err(at.coded(
                            "KSEM1604",
                            "integer literal outside signed 64-bit range; use u64(...)",
                        ));
                    }
                    values.push(v.expr);
                    if self.take(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            Stmt::Print(values)
        } else {
            let lhs = self.statement_expression(scope)?;
            if self.take("=") {
                let at = self.peek();
                let rhs = self.statement_expression(scope)?;
                if lhs.method {
                    return Err(at.error("cannot assign to a method"));
                }
                let rhs = if let Some(ty) = lhs.field_type {
                    Value::new(self.coerce(rhs, ty, at)?, ty).boxed()
                } else {
                    rhs.boxed()
                };
                let (target_site, target) = match lhs.expr {
                    super::Expr::At(id, inner) => (Some(id), *inner),
                    expr => (None, expr),
                };
                let target = match target {
                    super::Expr::UnboxValue(_, inner) | super::Expr::CheckUnion(_, inner)
                        if lhs.field_type.is_some() =>
                    {
                        *inner
                    }
                    expr => expr,
                };
                let assignment = match target {
                    super::Expr::Global(slot) if lhs.field_type.is_some() => {
                        Stmt::AssignGlobal(slot, rhs)
                    }
                    super::Expr::Index(container, key, array) => {
                        Stmt::SetIndex(*container, *key, rhs, array, lhs.field_type)
                    }
                    super::Expr::Member(container, field)
                    | super::Expr::OptionalMember(container, field) => {
                        Stmt::SetMember(*container, field, rhs)
                    }
                    _ => return Err(at.error("invalid assignment target")),
                };
                match target_site {
                    Some(id) => Stmt::Block(vec![Stmt::Site(id), assignment]),
                    None => assignment,
                }
            } else {
                Stmt::Eval(lhs.expr)
            }
        };
        self.expect(";")?;
        Ok(statement)
    }

    pub(super) fn next_text(&self) -> &'s str {
        self.tokens.get(self.cursor + 1).map_or("", |t| t.text)
    }

    pub(super) fn starts_loop_label(&self) -> bool {
        self.next_text() == ":"
            && self
                .tokens
                .get(self.cursor + 2)
                .is_some_and(|t| matches!(t.kind, "loop" | "while"))
    }

    pub(super) fn declaration(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        let mutable = matches!(self.peek().text, "var" | "let");
        self.cursor += 1;
        let name = self.identifier()?;
        let global = !in_function && depth == 0;
        self.check_declaration_name(name, global)?;
        let annotation = if self.take(":") {
            let start = self.cursor;
            let ty = self.type_name()?;
            if let Some(index) = &mut self.index {
                let tokens = &self.tokens[start..self.cursor];
                if matches!(ty, Type::Optional(_)) && tokens.len() == 3 && tokens[1].text == "|" {
                    index.spellings.insert(
                        name.offset,
                        format!("{} | {}", tokens[0].text, tokens[2].text),
                    );
                }
            }
            Some(ty)
        } else {
            None
        };
        let value = if self.take_initializer() {
            self.statement_expression(scope)?
        } else if annotation == Some(Type::Any) {
            Value::new(Expr::Null, Type::Null)
        } else {
            return Err(name.error("a non-any binding requires an initializer"));
        };
        if value.ty == Type::Void {
            return Err(name.coded("KSEM1505", "a void expression cannot initialize a binding"));
        }
        let ty = annotation.unwrap_or(value.ty);
        if !mutable && ty == Type::Object {
            if let Some(success) = self.decode_success(&value.expr) {
                self.decoded.insert(name.offset, success);
            }
        }
        let expr = self.coerce_at_path(value, ty, name, name.text)?;
        self.define_binding(scope, name, Binding::new(ty, mutable, None), expr, global)
    }

    fn check_declaration_name(&self, name: Token<'s>, global: bool) -> Result<(), Diagnostic> {
        if global && self.bundled.contains_key(name.text) {
            return Err(name.coded("K4003", format!("duplicate module binding '{}'", name.text)));
        }
        if global && self.signatures.contains_key(name.text) {
            return Err(name.error("name already declared"));
        }
        Ok(())
    }

    fn define_binding(
        &mut self,
        scope: &mut Scope<'s>,
        name: Token<'s>,
        binding: Binding,
        expr: Expr,
        global: bool,
    ) -> Result<Stmt, Diagnostic> {
        let ty = binding.ty;
        self.declare_type(name, ty, if binding.mutable { "var" } else { "const" });
        if global {
            if let Some(&index) = self.implicit_locals.get(name.text) {
                let local = self.tokens[index];
                let mut error = local.coded(
                    "KSEM1105",
                    "this assignment creates a local before the module binding is declared. Move the module declaration earlier or add 'var' to declare a local",
                );
                error.binding_origin = Some(Box::new(name.location()));
                return Err(error);
            }
            let id = self.globals.insert(name, binding)?;
            if matches!(
                ty,
                Type::Int | Type::Bool | Type::Float | Type::Char | Type::Func(_)
            ) {
                let fixed_function = match expr {
                    Expr::Function(id) => Some(id),
                    _ => None,
                };
                self.private_scalars
                    .insert(id, super::PrivateBinding { ty, fixed_function });
            }
            Ok(Stmt::DefineGlobal(id, Value::new(expr, ty).boxed()))
        } else {
            let slot = scope.insert(name, binding)?;
            Ok(match (ty, expr) {
                (Type::List(id), Expr::Array(entries))
                    if matches!(self.contracts.elements[id], Type::Int | Type::Float) =>
                {
                    Stmt::LetScalarArray(slot, self.contracts.elements[id], entries)
                }
                (_, expr) => Stmt::Let(slot, expr),
            })
        }
    }

    pub(super) fn binding_assignment(
        &mut self,
        scope: &mut Scope<'s>,
        global: bool,
    ) -> Result<Stmt, Diagnostic> {
        let origin = self.cursor;
        let name = self.identifier()?;
        let annotated = self.take(":");
        if !annotated {
            if let Some((binding, global)) = self.find_binding(scope, name.text) {
                return self.assign_binding(scope, name, binding, global);
            }
            if self.bundled.contains_key(name.text) || self.function_id(name.text).is_some() {
                return Err(self.assignment_target_error(name));
            }
        }
        self.check_declaration_name(name, global)?;
        if !annotated && !global && self.result.is_some() {
            self.implicit_locals.entry(name.text).or_insert(origin);
        }
        let annotation = if annotated {
            Some(self.type_name()?)
        } else {
            None
        };
        if !self.take_initializer() {
            return Err(self.peek().error("expected '='"));
        }
        let rhs = self.statement_expression(scope)?;
        let ty = annotation.unwrap_or(rhs.ty);
        let value = self.coerce_at_path(rhs, ty, name, name.text)?;
        self.define_binding(
            scope,
            name,
            Binding::new(ty, true, Some(origin)),
            value,
            global,
        )
    }

    pub(super) fn assignment(&mut self, scope: &mut Scope<'s>) -> Result<Stmt, Diagnostic> {
        let name = self.identifier()?;
        let (binding, global) = self
            .find_binding(scope, name.text)
            .ok_or_else(|| self.assignment_target_error(name))?;
        self.assign_binding(scope, name, binding, global)
    }

    fn assignment_target_error(&self, name: Token<'s>) -> Diagnostic {
        if self.bundled.contains_key(name.text) {
            name.coded("K4003", "cannot assign to an imported binding")
        } else {
            name.error("unknown binding")
        }
    }

    fn assign_binding(
        &mut self,
        scope: &mut Scope<'s>,
        name: Token<'s>,
        binding: Binding,
        global: bool,
    ) -> Result<Stmt, Diagnostic> {
        self.reference_type(name, binding.declaration);
        if !binding.mutable {
            return Err(name.error(format!(
                "cannot assign to immutable binding '{}'",
                name.text
            )));
        }
        self.expect("=")?;
        let rhs = self.statement_expression(scope)?;
        if !global {
            scope.assigned(binding.slot);
        }
        let actual = rhs.ty;
        let value = self
            .coerce_at_path(rhs, binding.ty, name, name.text)
            .map_err(|mut error| {
                // Preserve the assignment wording for errors on the binding itself.
                if error.code == "KSEM1505" && error.start == name.offset {
                    error.message = format!("cannot assign {actual} to {}", binding.ty);
                }
                error.binding_origin = binding
                    .origin
                    .map(|at| Box::new(self.tokens[at].location()));
                error
            })?;
        Ok(if global {
            if let Some(private) = self.private_scalars.get_mut(&binding.slot) {
                private.fixed_function = None;
            }
            Stmt::AssignGlobal(binding.slot, Value::new(value, binding.ty).boxed())
        } else {
            Stmt::Assign(binding.slot, value)
        })
    }

    pub(super) fn find_binding(
        &mut self,
        scope: &Scope<'s>,
        name: &str,
    ) -> Option<(Binding, bool)> {
        if let Some(binding) = scope.lookup(name) {
            return Some((binding, false));
        }
        let binding = self.globals.lookup(name)?;
        // Functions, methods and closures must see the same session slot.
        if self.result.is_some() {
            self.private_scalars.remove(&binding.slot);
        }
        Some((binding, true))
    }

    pub(super) fn reference_function(&mut self, name: Token<'s>) {
        if self.index.is_some() {
            if let Some(sig) = self.signatures.get(name.text) {
                self.reference_type(name, sig.declaration);
            }
        }
    }
    pub(super) fn temp(&mut self) -> usize {
        self.temp_slot -= 1;
        self.temp_slot
    }
}

pub(super) fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "var"
            | "const"
            | "fn"
            | "let"
            | "set"
            | "func"
            | "return"
            | "if"
            | "else"
            | "while"
            | "loop"
            | "break"
            | "continue"
            | "switch"
            | "case"
            | "await"
            | "match"
            | "try"
            | "catch"
            | "finally"
            | "throw"
            | "import"
            | "export"
            | "as"
            | "class"
            | "extends"
            | "implements"
            | "init"
            | "new"
            | "self"
            | "super"
            | "public"
            | "private"
            | "protected"
            | "static"
            | "override"
            | "final"
            | "abstract"
            | "intf"
            | "trait"
            | "from"
            | "default"
            | "type"
            | "true"
            | "false"
            | "null"
            | "int"
            | "float"
            | "num"
            | "str"
            | "char"
            | "bool"
            | "void"
            | "any"
    )
}

mod calls;
