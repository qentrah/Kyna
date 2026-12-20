use super::classes::Classes;
use super::expressions::Value;
use super::lexer::Token;
use super::scope::{Binding, Scope, Type};
use super::{Diagnostic, Function, Program, Stmt};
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
    pub(super) index: Option<super::inspection::Index<'s>>,
    tokens: Vec<Token<'s>>,
    pub(super) cursor: usize,
    pub(super) expression_start: usize,
    pub(super) operand_depth: usize,
    pub(super) globals: Scope<'s>,
    private_scalars: std::collections::BTreeMap<usize, super::PrivateBinding>,
    signatures: HashMap<&'s str, Signature>,
    pub(super) builtin_values: HashMap<&'s str, (usize, usize)>,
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
    types: Option<&mut Vec<super::IdentifierType>>,
) -> Result<Program, Diagnostic> {
    let interfaces = super::interfaces::Interfaces::index(&tokens)?;
    let classes = Classes::collect(&tokens)?;
    let contracts = super::contracts::Contracts::index(&tokens)?;
    let mut p = Parser {
        index: types.is_some().then(Default::default),
        interfaces,
        enums: Default::default(),
        classes,
        owner: None,
        extra: Vec::new(),
        top_function_count: 0,
        tokens,
        cursor: 0,
        expression_start: 0,
        operand_depth: 0,
        signatures: HashMap::new(),
        builtin_values: HashMap::new(),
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
                declaration: usize::MAX,
                id,
                params: host.params.clone(),
                result: host.result,
                signature_id,
                checked_result: host.result,
            },
        );
    }
    // Read top-level signatures before resolving bodies, including mutual recursion.
    let mut braces = 0usize;
    while !p.peek().text.is_empty() {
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
                        declaration: name.start,
                        id,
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
    let mut globals = Scope::default();
    let mut includes = Vec::new();
    while !p.peek().text.is_empty() {
        let start = p.cursor;
        if p.peek().text == "async" && matches!(p.next_text(), "fn" | "func") {
            p.cursor += 1;
        }
        if p.peek().text == "include"
            && p.next_text()
                .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '"')
        {
            // Single-source compilation and the REPL have no filesystem resolver.
            p.cursor += 1;
            let name = p.peek();
            if crate::namespaces::members(name.text).is_none() {
                return Err(name.coded(
                    "K4001",
                    "local includes require a file or project entry point",
                ));
            }
            if includes.contains(&name.text)
                || program.declarations.iter().any(|d| d.name == name.text)
            {
                return Err(
                    name.coded("K4003", format!("duplicate import binding '{}'", name.text))
                );
            }
            includes.push(name.text);
            p.cursor += 1;
            p.expect(";")?;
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
                locals.bind(*param, *ty, false)?;
                p.declare_type(*param, *ty, "parameter");
            }
            let main_cells = std::mem::take(&mut p.cells);
            p.result = Some(result);
            p.inferring = inferred.then(|| (name.text, Vec::new()));
            let body = p.block(&mut locals, true, 0)?;
            p.interfaces.substitutions.clear();
            if result != Type::Void && !always_returns(&body) {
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
            if p.index.is_some() {
                p.declare_type(
                    name,
                    Type::Func(p.signatures[name.text].signature_id),
                    "function",
                );
            }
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
            program.body.push(p.statement(&mut globals, false, 0)?);
        }
        program
            .body_offsets
            .resize(program.body.len(), p.tokens[start].start);
        let declaration = super::declarations::declaration(&p.tokens[start..p.cursor]);
        if declaration.kind != "include" && includes.contains(&declaration.name.as_str()) {
            return Err(p.tokens[start + 1].coded(
                "K4003",
                format!("duplicate module binding '{}'", declaration.name),
            ));
        }
        program.declarations.push(declaration);
    }
    if let Some(types) = types {
        *types = p.finish_index();
    }
    program.private_scalars = p.private_scalars;
    program.sites = p.sites;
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
            ids.push(param.start);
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
                .insert(param.text, Type::Parameter(param.start))
                .is_some()
            {
                return Err(param.error("duplicate generic parameter"));
            }
            self.contracts
                .parameters
                .insert(param.start, (param.text, bound));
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
                "=>" if self.next_text() == "{" => {
                    self.cursor += 1;
                    self.skip_body()?;
                    continue;
                }
                "fn" | "func" if self.starts_named_function() => {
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

    pub(super) fn previous(&self) -> Token<'s> {
        self.tokens[self.cursor - 1]
    }

    pub(super) fn site_id(&mut self, t: Token<'s>) -> usize {
        let site = super::SourceLocation {
            file: "<source>".into(),
            start: t.start,
            end: t.start + t.text.len(),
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
        self.expect("{")?;
        scope.enter();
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
        if self.next_text() == ":"
            || self.peek().for_header
            || matches!(self.peek().text, "while" | "loop")
        {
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
                let slot = scope.bind(name, Type::Any, false)?;
                self.declare_type(name, Type::Any, "catch");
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
            let token = self.peek();
            let condition = self
                .statement_expression(scope)?
                .require(Type::Bool, token)?;
            self.expect(")")?;
            let yes = self.block(scope, in_function, depth + 1)?;
            let no = if self.take("else") {
                if self.peek().text == "if" {
                    vec![self.statement(scope, in_function, depth + 1)?]
                } else {
                    self.block(scope, in_function, depth + 1)?
                }
            } else {
                Vec::new()
            };
            return Ok(Stmt::If(condition, yes, no));
        }
        let statement = if matches!(self.peek().text, "var" | "let" | "const" | "set") {
            self.declaration(scope, in_function, depth)?
        } else if self.next_text() == "=" {
            self.assignment(scope)?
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
                {
                    let value = self.statement_expression(scope)?;
                    if let Some((_, types)) = &mut self.inferring {
                        types.push(value.ty);
                    }
                    Stmt::Return(
                        self.coerce(value, result, token)
                            .map_err(|e| e.with_code("KSEM1507"))?,
                    )
                }
            }
        } else if self.peek().text == "print"
            && self.find_binding(scope, "print").is_none()
            && !self.signatures.contains_key("print")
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
                    super::Expr::Member(container, field) => {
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

    pub(super) fn declaration(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        let mutable = matches!(self.peek().text, "var" | "let");
        self.cursor += 1;
        let name = self.identifier()?;
        if !in_function && depth == 0 && self.signatures.contains_key(name.text) {
            return Err(name.error("name already declared"));
        }
        let annotation = if self.take(":") {
            let start = self.cursor;
            let ty = self.type_name()?;
            if let Some(index) = &mut self.index {
                let tokens = &self.tokens[start..self.cursor];
                if matches!(ty, Type::Optional(_)) && tokens.len() == 3 && tokens[1].text == "|" {
                    index.spellings.insert(
                        name.start,
                        format!("{} | {}", tokens[0].text, tokens[2].text),
                    );
                }
            }
            Some(ty)
        } else {
            None
        };
        let value = if self.take("=") {
            self.statement_expression(scope)?
        } else if annotation == Some(Type::Any) {
            Value::new(super::Expr::Null, Type::Null)
        } else {
            return Err(name.error("a non-any binding requires an initializer"));
        };
        if value.ty == Type::Void {
            return Err(name.coded("KSEM1505", "a void expression cannot initialize a binding"));
        }
        let ty = annotation.unwrap_or(value.ty);
        self.declare_type(name, ty, if mutable { "var" } else { "const" });
        let expr = self.coerce(value, ty, name)?;
        if !in_function && depth == 0 {
            let id = self.globals.bind(name, ty, mutable)?;
            if matches!(
                ty,
                Type::Int | Type::Bool | Type::Float | Type::Char | Type::Func(_)
            ) {
                let fixed_function = match expr {
                    super::Expr::Function(id) => Some(id),
                    _ => None,
                };
                self.private_scalars
                    .insert(id, super::PrivateBinding { ty, fixed_function });
            }
            Ok(Stmt::DefineGlobal(id, Value::new(expr, ty).boxed()))
        } else {
            let slot = scope.bind(name, ty, mutable)?;
            Ok(match (ty, expr) {
                (Type::List(id), super::Expr::Array(entries))
                    if matches!(self.contracts.elements[id], Type::Int | Type::Float) =>
                {
                    Stmt::LetScalarArray(slot, self.contracts.elements[id], entries)
                }
                (_, expr) => Stmt::Let(slot, expr),
            })
        }
    }

    pub(super) fn assignment(&mut self, scope: &mut Scope<'s>) -> Result<Stmt, Diagnostic> {
        let name = self.identifier()?;
        let (binding, global) = self
            .find_binding(scope, name.text)
            .ok_or_else(|| name.error("unknown binding"))?;
        self.reference_type(name, binding.declaration);
        if !binding.mutable {
            return Err(name.error(format!(
                "cannot assign to immutable binding '{}'",
                name.text
            )));
        }
        self.expect("=")?;
        let rhs = self.statement_expression(scope)?;
        let actual = rhs.ty;
        let value = self.coerce(rhs, binding.ty, name).map_err(|mut error| {
            if error.code == "KSEM1505" {
                error.message = format!("cannot assign {actual} to {}", binding.ty);
            }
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

    pub(super) fn temp(&mut self) -> usize {
        self.temp_slot -= 1;
        self.temp_slot
    }

    pub(super) fn coerce(
        &self,
        value: Value,
        expected: Type,
        at: Token<'s>,
    ) -> Result<super::Expr, Diagnostic> {
        // A field without an initializer can still be null. Keep nullable
        // reads boxed, but check its declaration in a non-null context.
        let value = match (value.ty, value.field_type) {
            (Type::Any, Some(declared))
                if !declared.dynamic() && !self.contracts.fits(Type::Null, expected) =>
            {
                Value::field(value.expr, declared)
            }
            _ => value,
        };
        if let Type::Record(expected_id) = expected {
            if let Type::Record(actual) = value.ty {
                self.check_record(actual, expected_id, &value.expr)
                    .map_err(|reason| at.coded("KSEM1506", reason))?;
                return Ok(value.expr);
            }
            if let Type::Class(id) = value.ty {
                if self
                    .classes
                    .conforms(id, &self.interfaces.records[expected_id], &self.contracts)
                {
                    return Ok(value.expr);
                }
                return Err(at.coded("KSEM1506", "class does not satisfy interface requirements"));
            }
        }
        if let Type::Class(actual) = value.ty {
            if expected == Type::Object
                || matches!(expected,Type::Class(parent) if self.classes.is_subclass(actual,parent))
            {
                return Ok(value.expr);
            }
        }
        let actual = value.ty;
        self.contracts
            .coerce(value, expected, at)
            .map_err(|mut error| {
                if matches!((actual, expected), (Type::List(_), Type::List(_))) {
                    error.message = format!(
                        "expected {}, found {}",
                        self.describe(expected, &mut 96),
                        self.describe(actual, &mut 96)
                    );
                }
                error
            })
    }

    pub(super) fn reference_function(&mut self, name: Token<'s>) {
        if self.index.is_some() {
            if let Some(sig) = self.signatures.get(name.text) {
                self.reference_type(name, sig.declaration);
            }
        }
    }

    pub(super) fn function_id(&self, name: &str) -> Option<(usize, usize)> {
        self.signatures
            .get(name)
            .filter(|s| s.generic.is_empty() && s.future.is_none())
            .map(|s| (s.id, s.signature_id))
    }

    pub(super) fn call_builtin(
        &mut self,
        name: Token<'s>,
        mut args: Vec<Value>,
    ) -> Result<Value, Diagnostic> {
        let async_signature: Option<(&str, &[Type], Type)> = match name.text {
            "readFileAsync" => Some(("read_file_async", &[Type::Text], Type::Text)),
            "writeFileAsync" => Some(("write_file_async", &[Type::Text, Type::Text], Type::Bool)),
            "fetchAsync" if args.len() == 1 => {
                Some(("service_fetch_url_async", &[Type::Text], Type::Object))
            }
            "fetchAsync" => Some((
                "service_fetch_async",
                &[Type::Text, Type::Object],
                Type::Object,
            )),
            _ => None,
        };
        if let Some((runtime, params, output)) = async_signature {
            if args.len() != params.len() {
                return Err(name.coded("KSEM1204", "incorrect async argument count"));
            }
            let operands = args
                .into_iter()
                .zip(params)
                .map(|(arg, ty)| self.coerce_argument(arg, *ty))
                .collect::<Result<_, _>>()?;
            let result = self.contracts.future(output);
            return Ok(Value::new(
                super::Expr::Builtin(super::Builtin { runtime, result }, operands),
                result,
            ));
        }
        if name.text == "delay" {
            let [ms]: [Value; 1] = args
                .try_into()
                .map_err(|_| name.coded("KSEM1201", "delay expects milliseconds"))?;
            let result = self.contracts.future(Type::Void);
            return Ok(Value::new(
                super::Expr::Builtin(
                    super::Builtin {
                        runtime: "delay",
                        result,
                    },
                    vec![self.coerce_argument(ms, Type::Int)?],
                ),
                result,
            ));
        }
        if matches!(name.text, "schedule" | "cancel") {
            let [task]: [Value; 1] = args
                .try_into()
                .map_err(|_| name.coded("KSEM1201", "expected one future"))?;
            if !matches!(task.ty, Type::Future(_)) {
                return Err(name.coded("KSEM1202", "expected a future"));
            }
            let (runtime, result) = if name.text == "schedule" {
                ("schedule", task.ty)
            } else {
                ("cancel", Type::Bool)
            };
            return Ok(Value::new(
                super::Expr::Builtin(super::Builtin { runtime, result }, vec![task.expr]),
                result,
            ));
        }
        if matches!(name.text, "bytesFromArray" | "bytesToArray") {
            let byte = Type::Narrow(super::scope::Width::parse("u8").unwrap());
            let list = self.contracts.list(byte);
            if name.text == "bytesFromArray" && args.len() == 1 {
                let value = args.remove(0);
                args.push(Value::new(self.coerce_argument(value, list)?, list));
            }
            let mut result = super::builtins::call(name, args)?;
            if name.text == "bytesToArray" {
                result.ty = list;
            }
            return Ok(result);
        }
        if matches!(name.text, "u64" | "f32" | "i64" | "f64")
            && args
                .iter()
                .any(|v| !v.ty.numeric() && !matches!(v.ty, Type::Any | Type::Num))
        {
            return Err(name.coded("KSEM1202", "expected a number"));
        }
        if let Some(width) = super::scope::Width::parse(name.text) {
            let [value]: [Value; 1] = args
                .try_into()
                .map_err(|_| name.coded("KSEM1201", "integer conversion expects one argument"))?;
            let value = if matches!(value.ty, Type::U64 | Type::F32 | Type::Float | Type::Num) {
                Value::new(
                    super::Expr::Builtin(
                        super::Builtin {
                            runtime: "to_i64",
                            result: Type::Int,
                        },
                        vec![value.boxed()],
                    ),
                    Type::Int,
                )
            } else {
                value
            };
            if !matches!(value.ty, Type::Int | Type::Narrow(_) | Type::Any) {
                return Err(name.coded("KSEM1202", "expected an integer"));
            }
            let ty = Type::Narrow(width);
            return Ok(Value::new(
                super::Expr::UnboxValue(ty, Box::new(value.boxed())),
                ty,
            ));
        }
        let value_index = match name.text {
            "push" | "enqueue" | "@array.push" => Some(1),
            "@array.set" => Some(2),
            _ => None,
        };
        if let (Some(index), Some(Type::List(id))) = (value_index, args.first().map(|a| a.ty)) {
            if index < args.len() {
                let value = args.remove(index);
                let element = self.contracts.elements[id];
                args.insert(
                    index,
                    Value::new(self.coerce(value, element, name)?, element),
                );
            }
        }
        super::builtins::call(name, args)
    }

    pub(super) fn coerce_argument(
        &self,
        value: Value,
        expected: Type,
    ) -> Result<super::Expr, Diagnostic> {
        let at = self.tokens[value.argument_start];
        self.coerce(value, expected, at)
            .map_err(|e| e.with_code("KSEM1202"))
    }

    pub(super) fn call(&mut self, name: Token<'s>, args: Vec<Value>) -> Result<Value, Diagnostic> {
        if let Some(sig) = self.signatures.get(name.text) {
            if self
                .inferring
                .as_ref()
                .is_some_and(|(current, _)| *current == name.text)
            {
                return Err(name.coded(
                    "KSEM1503",
                    "recursive function requires an explicit return type",
                ));
            }
            if sig.params.len() != args.len() {
                return Err(name.coded(
                    "KSEM1201",
                    format!(
                        "{} expects {} arguments, got {}",
                        name.text,
                        sig.params.len(),
                        args.len()
                    ),
                ));
            }
            if !sig.generic.is_empty() {
                let mut inferred = HashMap::new();
                for (value, &formal) in args.iter().zip(&sig.params) {
                    self.infer(
                        formal,
                        value.ty,
                        &mut inferred,
                        self.tokens[value.argument_start],
                    )?;
                }
                if sig.generic.iter().any(|id| !inferred.contains_key(id)) {
                    return Err(name.coded("KSEM1202", "cannot infer generic arguments"));
                }
                let (params, formal_result, id) = (sig.params.clone(), sig.result, sig.id);
                let mut checked = Vec::new();
                for (value, formal) in args.into_iter().zip(params) {
                    let expected = self.substitute(formal, &inferred, name)?;
                    let expr = self.coerce_argument(value, expected)?;
                    checked.push(if matches!(formal, Type::Parameter(_)) {
                        Value::new(expr, expected).boxed()
                    } else {
                        expr
                    });
                }
                let result = self.substitute(formal_result, &inferred, name)?;
                let call = super::Expr::Call(id, checked);
                let expr = if matches!(formal_result, Type::Parameter(_)) && !result.dynamic() {
                    super::Expr::UnboxValue(result, Box::new(call))
                } else {
                    call
                };
                return Ok(Value::new(expr, result));
            }
            if let Some(future) = sig.future {
                let arguments = args
                    .into_iter()
                    .zip(&sig.params)
                    .map(|(arg, &ty)| Ok(Value::new(self.coerce_argument(arg, ty)?, ty).boxed()))
                    .collect::<Result<Vec<_>, Diagnostic>>()?;
                return Ok(Value::new(
                    super::Expr::Defer(Box::new(super::Expr::Function(sig.id)), arguments),
                    future,
                ));
            }
            let args = args
                .into_iter()
                .zip(&sig.params)
                .map(|(v, ty)| self.coerce_argument(v, *ty))
                .collect::<Result<_, _>>()?;
            let expr = super::Expr::Call(sig.id, args);
            let expr = if sig.result != sig.checked_result && !sig.checked_result.dynamic() {
                super::Expr::UnboxValue(sig.checked_result, Box::new(expr))
            } else {
                expr
            };
            Ok(Value::new(expr, sig.checked_result))
        } else {
            self.call_builtin(name, args)
        }
    }
}

pub(super) fn always_returns(body: &[Stmt]) -> bool {
    body.iter().any(|s| match s {
        Stmt::Return(_) | Stmt::ReturnVoid | Stmt::Throw(_) => true,
        Stmt::Try {
            body,
            catch,
            finally,
        } => {
            always_returns(finally)
                || always_returns(body)
                    && catch
                        .as_ref()
                        .is_none_or(|(_, handler)| always_returns(handler))
        }
        // A lowered switch has a single-pass loop ending with its own break.
        Stmt::Loop {
            id,
            condition: None,
            body,
            ..
        } if matches!(body.last(),Some(Stmt::Break(target)) if target==id) => {
            always_returns(&body[..body.len() - 1])
        }
        Stmt::Block(stmts) => always_returns(stmts),
        Stmt::If(_, yes, no) => always_returns(yes) && always_returns(no),
        _ => false,
    })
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
