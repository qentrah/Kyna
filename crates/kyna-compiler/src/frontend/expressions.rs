use super::lexer::{decode_string, Token};
use super::parser::Parser;
use super::scope::{Scope, Type};
use super::{BinaryOp, Comparison, Diagnostic, Expr};

pub(super) struct Value {
    pub expr: Expr,
    pub ty: Type,
    pub field_type: Option<Type>,
    pub method: bool,
}

impl Value {
    pub(super) fn new(expr: Expr, ty: Type) -> Self {
        Self {
            expr,
            ty,
            field_type: None,
            method: false,
        }
    }

    pub fn boxed(self) -> Expr {
        if self.ty.dynamic() {
            self.expr
        } else {
            Expr::BoxValue(Box::new(self.expr))
        }
    }

    pub fn require(self, expected: Type, at: Token<'_>) -> Result<Expr, Diagnostic> {
        if self.ty == expected {
            Ok(self.expr)
        } else if let Type::Optional(inner) = expected {
            if self.ty == Type::Null || self.ty.scalar() == Some(inner) || self.ty == Type::Any {
                Ok(self.boxed())
            } else {
                Err(at.error(format!("expected {expected}, found {}", self.ty)))
            }
        } else if expected == Type::Num && self.ty.numeric() {
            Ok(self.boxed())
        } else if expected == Type::Array && matches!(self.ty, Type::List(_)) {
            Ok(self.expr)
        } else if expected == Type::Any {
            Ok(self.boxed())
        } else if self.ty == Type::Any {
            Ok(Expr::UnboxValue(expected, Box::new(self.expr)))
        } else {
            Err(at.error(format!("expected {expected}, found {}", self.ty)))
        }
    }

    fn into_number(self, at: Token<'_>) -> Result<Box<Expr>, Diagnostic> {
        match self.ty {
            Type::Int => Ok(Box::new(Expr::ToFloat(Box::new(self.expr)))),
            Type::Float => Ok(Box::new(self.expr)),
            _ => Err(at.error("division requires numeric operands")),
        }
    }

    pub(super) fn binary(self, op: Token<'_>, right: Value) -> Result<Self, Diagnostic> {
        if matches!(op.text, "&&" | "||") {
            let left = Box::new(self.require(Type::Bool, op)?);
            let right = Box::new(right.require(Type::Bool, op)?);
            return Ok(Self::new(
                if op.text == "&&" {
                    Expr::And(left, right)
                } else {
                    Expr::Or(left, right)
                },
                Type::Bool,
            ));
        }
        if self.ty.dynamic()
            || right.ty.dynamic()
            || matches!(op.text, "==" | "!=")
                && (self.ty != right.ty && !(self.ty.numeric() && right.ty.numeric())
                    || matches!(
                        self.ty,
                        Type::Array | Type::Object | Type::Null | Type::Void
                    ))
        {
            let operator = match op.text {
                "+" => BinaryOp::Add,
                "-" => BinaryOp::Sub,
                "*" => BinaryOp::Mul,
                "/" => BinaryOp::Div,
                "%" => BinaryOp::Rem,
                _ => BinaryOp::Compare(comparison(op.text)),
            };
            let ty = if matches!(operator, BinaryOp::Compare(_)) {
                Type::Bool
            } else {
                Type::Any
            };
            return Ok(Self::new(
                Expr::DynamicBinary(operator, Box::new(self.boxed()), Box::new(right.boxed())),
                ty,
            ));
        }
        if op.text == "+" && (self.ty == Type::Text || right.ty == Type::Text) {
            return Ok(Self::new(
                Expr::Concat(Box::new(self.expr), Box::new(right.expr)),
                Type::Text,
            ));
        }
        if matches!(op.text, "+" | "-" | "*") && (self.ty == Type::Float || right.ty == Type::Float)
        {
            let left = self.into_number(op)?;
            let right = right.into_number(op)?;
            let expr = match op.text {
                "+" => Expr::FloatAdd(left, right),
                "-" => Expr::FloatSub(left, right),
                _ => Expr::FloatMul(left, right),
            };
            return Ok(Self::new(expr, Type::Float));
        }
        if matches!(op.text, "+" | "-" | "*" | "%") {
            let left = Box::new(self.require(Type::Int, op)?);
            let right = Box::new(right.require(Type::Int, op)?);
            let expr = match op.text {
                "+" => Expr::Add(left, right),
                "-" => Expr::Sub(left, right),
                "%" => Expr::Rem(left, right),
                _ => Expr::Mul(left, right),
            };
            return Ok(Self::new(expr, Type::Int));
        }
        if op.text == "/" {
            return Ok(Self::new(
                Expr::Div(self.into_number(op)?, right.into_number(op)?),
                Type::Float,
            ));
        }
        let numeric = Type::numeric;
        let comparison = comparison(op.text);
        if !(numeric(self.ty) && numeric(right.ty)
            || self.ty == right.ty && matches!(comparison, Comparison::Eq | Comparison::Ne))
        {
            return Err(op.error("unsupported comparison for these operand types"));
        }
        Ok(Self::new(
            Expr::Compare(comparison, Box::new(self.expr), Box::new(right.expr)),
            Type::Bool,
        ))
    }
}

fn comparison(op: &str) -> Comparison {
    match op {
        "==" => Comparison::Eq,
        "!=" => Comparison::Ne,
        "<" => Comparison::Lt,
        "<=" => Comparison::Le,
        ">" => Comparison::Gt,
        ">=" => Comparison::Ge,
        _ => unreachable!(),
    }
}

impl<'s> Parser<'s> {
    pub(super) fn statement_expression(
        &mut self,
        scope: &mut Scope<'s>,
    ) -> Result<Value, Diagnostic> {
        self.expression_start = self.cursor;
        self.expression(scope, 0)
    }

    pub(super) fn expression(
        &mut self,
        scope: &mut Scope<'s>,
        minimum: u8,
    ) -> Result<Value, Diagnostic> {
        let mut value = self.operand(scope)?;
        loop {
            let op = self.peek();
            let precedence = match op.text {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" => 3,
                "<" | "<=" | ">" | ">=" => 4,
                "+" | "-" => 5,
                "*" | "/" | "%" => 6,
                _ => break,
            };
            if precedence < minimum {
                break;
            }
            self.cursor += 1;
            value = value.binary(op, self.expression(scope, precedence + 1)?)?;
        }
        Ok(value)
    }

    fn operand(&mut self, scope: &mut Scope<'s>) -> Result<Value, Diagnostic> {
        if self.operand_depth >= 32 {
            return Err(self
                .peek()
                .error("native expression nesting exceeds 32 levels"));
        }
        self.operand_depth += 1;
        let result = self
            .parse_operand(scope)
            .and_then(|value| self.postfix(scope, value));
        self.operand_depth -= 1;
        result
    }

    fn parse_operand(&mut self, scope: &mut Scope<'s>) -> Result<Value, Diagnostic> {
        let token = self.peek();
        if self.cursor - self.expression_start >= 256 {
            return Err(token.error("native expression exceeds the 256-token limit"));
        }
        if self.take("-") {
            if self.take("9223372036854775808") {
                return Ok(Value::new(Expr::Int(i64::MIN), Type::Int));
            }
            let value = self.operand(scope)?;
            if value.ty == Type::Float {
                return Ok(Value::new(
                    Expr::FloatMul(Box::new(Expr::Float(-1.0)), Box::new(value.expr)),
                    Type::Float,
                ));
            }
            let value = value.require(Type::Int, token)?;
            return Ok(Value::new(
                Expr::Sub(Box::new(Expr::Int(0)), Box::new(value)),
                Type::Int,
            ));
        }
        if self.take("!") {
            let value = self.operand(scope)?.require(Type::Bool, token)?;
            return Ok(Value::new(Expr::Not(Box::new(value)), Type::Bool));
        }
        if self.take("(") {
            let value = self.expression(scope, 0)?;
            self.expect(")")?;
            return Ok(value);
        }
        if self.take("new") {
            return self.construct(scope);
        }
        if self.take("super") {
            return self.super_call(scope, token);
        }
        if self.take("self") {
            let id = self
                .owner
                .ok_or_else(|| token.error("self outside a method"))?;
            return Ok(Value::new(Expr::Local(0), Type::Class(id)));
        }
        if self.take("await") {
            return self.operand(scope);
        }
        if self.take("match") {
            return self.match_value(scope);
        }
        if self.take("if") {
            self.expect("(")?;
            let condition = self.expression(scope, 0)?.require(Type::Bool, token)?;
            self.expect(")")?;
            let yes = self.value_block(scope)?;
            self.expect("else")?;
            let no = self.value_block(scope)?.require(yes.ty, token)?;
            return Ok(Value::new(
                Expr::If(Box::new(condition), Box::new(yes.expr), Box::new(no)),
                yes.ty,
            ));
        }
        if self.take("[") {
            let items = self.arguments(scope, "]")?;
            let ty = items
                .first()
                .map(|v| v.ty)
                .filter(|ty| items.iter().all(|item| item.ty == *ty))
                .map(|t| self.contracts.list(t))
                .unwrap_or(Type::Array);
            let values = items.into_iter().map(Value::boxed).collect();
            return Ok(Value::new(Expr::Array(values), ty));
        }
        if self.take("{") {
            let mut fields = Vec::new();
            if !self.take("}") {
                loop {
                    let token = self.peek();
                    let name = if token.text.starts_with('"') {
                        self.cursor += 1;
                        decode_string(token.text)
                    } else {
                        self.identifier()?.text.to_owned()
                    };
                    self.expect(":")?;
                    fields.push((name, self.expression(scope, 0)?.boxed()));
                    if self.take("}") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            return Ok(Value::new(Expr::Object(fields), Type::Object));
        }
        if token.text.starts_with('\'') {
            self.cursor += 1;
            let decoded = decode_string(token.text);
            let mut chars = decoded.chars();
            let ch = chars
                .next()
                .ok_or_else(|| token.error("empty character literal"))?;
            if chars.next().is_some() {
                return Err(token.error("expected one character"));
            }
            return Ok(Value::new(Expr::Char(ch), Type::Char));
        }
        if self.take("null") {
            return Ok(Value::new(Expr::Null, Type::Null));
        }
        if self.take("true") || self.take("false") {
            return Ok(Value::new(Expr::Bool(token.text == "true"), Type::Bool));
        }
        if token.text.starts_with('"') {
            self.cursor += 1;
            return Ok(Value::new(
                Expr::Text(decode_string(token.text)),
                Type::Text,
            ));
        }
        if token.text.starts_with(|c: char| c.is_ascii_digit()) {
            self.cursor += 1;
            if token.text.contains('.') {
                let float = token
                    .text
                    .parse::<f64>()
                    .map_err(|_| token.error("invalid float literal"))?;
                if !float.is_finite() {
                    return Err(token.error("float literal out of range"));
                }
                return Ok(Value::new(Expr::Float(float), Type::Float));
            }
            let int = token
                .text
                .parse()
                .map_err(|_| token.error("integer literal outside signed 64-bit range"))?;
            return Ok(Value::new(Expr::Int(int), Type::Int));
        }
        let mut name = if self.peek().text=="any" && self.next_text()=="(" {let name=self.peek();self.cursor+=1;name} else {self.identifier()?};
        if let Some((binding, global)) = self.find_binding(scope, name.text) {
            let expr = if global {
                let value = Expr::Global(binding.slot);
                if binding.ty.dynamic() {
                    value
                } else {
                    Expr::UnboxValue(binding.ty, Box::new(value))
                }
            } else {
                Expr::Local(binding.slot)
            };
            return Ok(Value::new(expr, binding.ty));
        }
        if self.current_closure == Some(name.text) {
            return Ok(Value::new(Expr::SelfClosure, Type::Any));
        }
        if self.peek().text == "." {
            self.cursor += 1;
            let member = self.identifier()?;
            name.text = super::builtins::namespace_builtin(name.text, member.text)
                .ok_or_else(|| member.error("unknown builtin namespace member"))?;
        }
        if self.take("(") {
            let args = self.arguments(scope, ")")?;
            return self.call(name, args);
        }
        if let Some((id, signature)) = self.function_id(name.text) {
            return Ok(Value::new(Expr::Function(id), Type::Func(signature)));
        }
        Err(name.error(format!("unknown binding '{}'", name.text)))
    }

    pub(super) fn arguments(
        &mut self,
        scope: &mut Scope<'s>,
        end: &str,
    ) -> Result<Vec<Value>, Diagnostic> {
        let mut args = Vec::new();
        if !self.take(end) {
            loop {
                args.push(self.expression(scope, 0)?);
                if self.take(end) {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(args)
    }

    fn postfix(&mut self, scope: &mut Scope<'s>, mut value: Value) -> Result<Value, Diagnostic> {
        loop {
            if self.cursor - self.expression_start >= 256 {
                return Err(self
                    .peek()
                    .error("native expression exceeds the 256-token limit"));
            }
            if self.take(".") {
                let member = self.identifier()?;
                if let Type::Class(id) = value.ty {
                    value = self.member(value, id, member, scope)?;
                    continue;
                }
                if !matches!(value.ty, Type::Object | Type::Any) {
                    return Err(member.error("member access requires an object"));
                }
                value = Value::new(
                    Expr::Member(Box::new(value.expr), member.text.to_owned()),
                    Type::Any,
                );
            } else if self.take("[") {
                let token = self.peek();
                let key = self.expression(scope, 0)?;
                let index = match value.ty {
                    Type::Array | Type::List(_) => key.require(Type::Int, token)?,
                    Type::Object => key.require(Type::Text, token)?,
                    Type::Any => key.boxed(),
                    _ => return Err(token.error("indexing requires an array or object")),
                };
                self.expect("]")?;
                let expr = Expr::Index(Box::new(value.expr), Box::new(index));
                if let Type::List(id) = value.ty {
                    let ty = self.contracts.elements[id];
                    let mut item = Value::new(
                        if ty.dynamic() {
                            expr
                        } else {
                            Expr::UnboxValue(ty, Box::new(expr))
                        },
                        ty,
                    );
                    item.field_type = Some(ty);
                    value = item;
                } else {
                    value = Value::new(expr, Type::Any);
                }
            } else if self.take("(") {
                let at = self.peek();
                let args = self.arguments(scope, ")")?;
                let (result, args) = match value.ty {
                    Type::Any | Type::Func(usize::MAX) => {
                        (Type::Any, args.into_iter().map(Value::boxed).collect())
                    }
                    Type::Func(id) => {
                        let sig = &self.contracts.signatures[id];
                        if args.len() != sig.0.len() {
                            return Err(at.error("incorrect callable argument count"));
                        }
                        let args = args
                            .into_iter()
                            .zip(&sig.0)
                            .map(|(v, ty)| Ok(Value::new(self.coerce(v, *ty, at)?, *ty).boxed()))
                            .collect::<Result<_, Diagnostic>>()?;
                        (sig.1, args)
                    }
                    _ => return Err(at.coded("KSEM1203", "binding is not callable")),
                };
                let expr = Expr::Invoke(Box::new(value.expr), args);
                value = Value::new(
                    if result.dynamic() {
                        expr
                    } else {
                        Expr::UnboxValue(result, Box::new(expr))
                    },
                    result,
                );
            } else {
                return Ok(value);
            }
        }
    }
}
