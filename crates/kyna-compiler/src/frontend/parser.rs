use super::classes::Classes;
use super::expressions::Value;
use super::lexer::Token;
use super::scope::{Binding, Scope, Type};
use super::{Diagnostic, Function, Program, Stmt};
use std::collections::HashMap;

struct Signature<'s> {
    id: usize,
    params: Vec<(Token<'s>, Type)>,
    result: Type,
    signature_id: usize,
}

pub(super) struct Parser<'s> {
    tokens: Vec<Token<'s>>,
    pub(super) cursor: usize,
    pub(super) expression_start: usize,
    pub(super) operand_depth: usize,
    pub(super) globals: Scope<'s>,
    signatures: HashMap<&'s str, Signature<'s>>,
    pub(super) result: Option<Type>,
    pub(super) classes: Classes<'s>,
    pub(super) owner: Option<usize>,
    pub(super) extra: Vec<Option<Function>>,
    pub(super) top_function_count: usize,
    pub(super) loops: Vec<(Option<&'s str>, usize, bool)>,
    pub(super) next_loop: usize,
    pub(super) contracts: super::contracts::Contracts<'s>,
    temp_slot: usize,
    pub(super) cells: std::collections::BTreeSet<usize>,
    pub(super) current_closure: Option<&'s str>,
}

pub(super) fn program(tokens: Vec<Token<'_>>) -> Result<Program, Diagnostic> {
    let classes = Classes::collect(&tokens)?;
    let contracts = super::contracts::Contracts::index(&tokens)?;
    let mut p = Parser {
        classes,
        owner: None,
        extra: Vec::new(),
        top_function_count: 0,
        tokens,
        cursor: 0,
        expression_start: 0,
        operand_depth: 0,
        signatures: HashMap::new(),
        globals: Scope::default(),
        result: None,
        loops: Vec::new(),
        next_loop: 0,
        temp_slot: usize::MAX,
        contracts,
        cells: Default::default(),
        current_closure: None,
    };
    // Read top-level signatures before resolving bodies, including mutual recursion.
    let mut braces = 0usize;
    while !p.peek().text.is_empty() {
        if braces == 0 && p.take("type") {
            p.type_alias()?;
        } else if braces == 0 && p.next_text() != "(" && (p.take("fn") || p.take("func")) {
            let (name, params, result) = p.signature()?;
            let id = p.signatures.len();
            let signature_id = p
                .contracts
                .signature(params.iter().map(|(_, t)| *t).collect(), result);
            if p.signatures
                .insert(
                    name.text,
                    Signature {
                        id,
                        params,
                        result,
                        signature_id,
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
        cells: Default::default(),
        functions: Vec::new(),
        body: Vec::new(),
    };
    let mut globals = Scope::default();
    while !p.peek().text.is_empty() {
        if p.take("type") {
            let name = p.name()?;
            p.expect("=")?;
            let _ = p.type_name()?;
            p.expect(";")?;
            debug_assert!(p.contracts.aliases.contains_key(name.text));
        } else if p.take("intf") {
            p.interface_declaration()?;
        } else if p.take("class") {
            p.class_declaration()?;
        } else if p.take("fn") || p.take("func") {
            let (name, params, result) = p.signature()?;
            if p.globals.lookup(name.text).is_some() {
                return Err(name.error("name already declared"));
            }
            let mut locals = Scope::default();
            for (param, ty) in &params {
                locals.bind(*param, *ty, false)?;
            }
            let main_cells = std::mem::take(&mut p.cells);
            p.result = Some(result);
            let body = p.block(&mut locals, true, 0)?;
            if result != Type::Void && !always_returns(&body) {
                return Err(name.error("function requires a return value on every path"));
            }
            p.result = None;
            program.functions.push(Function {
                cells: std::mem::replace(&mut p.cells, main_cells),
                params: params.into_iter().map(|(_, ty)| ty).collect(),
                result,
                body,
            });
        } else {
            program.body.push(p.statement(&mut globals, false, 0)?);
        }
    }
    program.cells = p.cells;
    program.functions.extend(
        p.extra
            .into_iter()
            .map(|f| f.expect("all declared methods compiled")),
    );
    Ok(program)
}

type ParsedSignature<'s> = (Token<'s>, Vec<(Token<'s>, Type)>, Type);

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

    pub(super) fn name(&mut self) -> Result<Token<'s>, Diagnostic> {
        let token = self.identifier()?;
        if matches!(token.text, "print" | "argInt") {
            return Err(token.error("shadowing a native builtin is unsupported"));
        }
        Ok(token)
    }

    pub(super) fn signature(&mut self) -> Result<ParsedSignature<'s>, Diagnostic> {
        let name = self.name()?;
        let params = self.parameters()?;
        let ty = if self.take(":") {
            self.type_name()?
        } else {
            self.inferred_result()?
        };
        Ok((name, params, ty))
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
                let parameter = self.name()?;
                self.expect(":")?;
                params.push((parameter, self.type_name()?));
                if self.take(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(params)
    }

    pub(super) fn block(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Vec<Stmt>, Diagnostic> {
        self.expect("{")?;
        scope.enter();
        let mut body = Vec::new();
        while !self.take("}") {
            if self.peek().text.is_empty() {
                return Err(self.peek().error("expected '}'"));
            }
            body.push(self.statement(scope, in_function, depth)?);
        }
        scope.leave();
        Ok(body)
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
        if self.next_text() == ":" || matches!(self.peek().text, "while" | "loop") {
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
                let name = self.name()?;
                self.expect(")")?;
                scope.enter();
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
                    Stmt::Return(self.coerce(value, result, token)?)
                }
            }
        } else if self.take("print") {
            self.expect("(")?;
            let mut values = Vec::new();
            if !self.take(")") {
                loop {
                    values.push(self.statement_expression(scope)?.expr);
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
                let target = match lhs.expr {
                    super::Expr::UnboxValue(_, inner) if lhs.field_type.is_some() => *inner,
                    expr => expr,
                };
                match target {
                    super::Expr::Index(container, key) => Stmt::SetIndex(*container, *key, rhs),
                    super::Expr::Member(container, field) => {
                        Stmt::SetMember(*container, field, rhs)
                    }
                    _ => return Err(at.error("invalid assignment target")),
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
        let name = self.name()?;
        if !in_function && depth == 0 && self.signatures.contains_key(name.text) {
            return Err(name.error("name already declared"));
        }
        let annotation = if self.take(":") {
            Some(self.type_name()?)
        } else {
            None
        };
        self.expect("=")?;
        let value = self.statement_expression(scope)?;
        let ty = annotation.unwrap_or(value.ty);
        let expr = self.coerce(value, ty, name)?;
        if !in_function && depth == 0 {
            let id = self.globals.bind(name, ty, mutable)?;
            Ok(Stmt::DefineGlobal(id, Value::new(expr, ty).boxed()))
        } else {
            Ok(Stmt::Let(scope.bind(name, ty, mutable)?, expr))
        }
    }

    pub(super) fn assignment(&mut self, scope: &mut Scope<'s>) -> Result<Stmt, Diagnostic> {
        let name = self.identifier()?;
        let (binding, global) = self
            .find_binding(scope, name.text)
            .ok_or_else(|| name.error("unknown binding"))?;
        if !binding.mutable {
            return Err(name.coded("KSEM1505", "cannot assign to immutable binding"));
        }
        self.expect("=")?;
        let rhs = self.statement_expression(scope)?;
        let value = self.coerce(rhs, binding.ty, name)?;
        Ok(if global {
            Stmt::AssignGlobal(binding.slot, Value::new(value, binding.ty).boxed())
        } else {
            Stmt::Assign(binding.slot, value)
        })
    }

    pub(super) fn find_binding(&self, scope: &Scope<'s>, name: &str) -> Option<(Binding, bool)> {
        scope
            .lookup(name)
            .map(|b| (b, false))
            .or_else(|| self.globals.lookup(name).map(|b| (b, true)))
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
        if let Type::Class(actual) = value.ty {
            if expected == Type::Object
                || matches!(expected,Type::Class(parent) if self.classes.is_subclass(actual,parent))
            {
                return Ok(value.expr);
            }
        }
        self.contracts.coerce(value, expected, at)
    }

    pub(super) fn function_id(&self, name: &str) -> Option<(usize, usize)> {
        self.signatures.get(name).map(|s| (s.id, s.signature_id))
    }

    pub(super) fn call(&self, name: Token<'s>, args: Vec<Value>) -> Result<Value, Diagnostic> {
        if let Some(sig) = self.signatures.get(name.text) {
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
            let args = args
                .into_iter()
                .zip(&sig.params)
                .map(|(v, (_, ty))| self.coerce(v, *ty, name))
                .collect::<Result<_, _>>()?;
            Ok(Value::new(super::Expr::Call(sig.id, args), sig.result))
        } else {
            super::builtins::call(name, args)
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
        Stmt::Block(stmts) => always_returns(stmts),
        Stmt::If(_, yes, no) => always_returns(yes) && always_returns(no),
        _ => false,
    })
}

fn is_keyword(word: &str) -> bool {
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
