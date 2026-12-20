use super::lexer::{decode_string, Token};
use super::parser::Parser;
use super::scope::{Scope, Type};
use super::{BinaryOp, Comparison, Diagnostic, Expr};

pub(super) struct Value {
    pub expr: Expr,
    pub ty: Type,
    pub field_type: Option<Type>,
    pub method: bool,
    pub argument_start: usize,
}

impl Value {
    pub(super) fn new(expr: Expr, ty: Type) -> Self {
        Self {
            expr,
            ty,
            field_type: None,
            method: false,
            argument_start: 0,
        }
    }

    pub(super) fn field(expr: Expr, ty: Type) -> Self {
        let mut value = Self::new(
            if ty.dynamic() {
                expr
            } else {
                Expr::UnboxValue(ty, Box::new(expr))
            },
            ty,
        );
        value.field_type = Some(ty);
        value
    }

    fn at(mut self, site: usize) -> Self {
        self.expr = Expr::At(site, Box::new(self.expr));
        self
    }

    pub fn boxed(self) -> Expr {
        if self.ty.dynamic() {
            self.expr
        } else {
            Expr::BoxValue(Box::new(self.expr))
        }
    }

    pub fn require(self, expected: Type, at: Token<'_>) -> Result<Expr, Diagnostic> {
        if self.ty == expected || matches!(self.ty, Type::Narrow(_)) && expected == Type::Int {
            Ok(self.expr)
        } else if expected == Type::U64
            && (matches!(self.expr, Expr::Int(n) if n>=0)
                || matches!(self.ty,Type::Narrow(w) if !w.signed))
        {
            Ok(Expr::Builtin(
                super::Builtin {
                    result: Type::U64,
                    runtime: "to_u64",
                },
                vec![self.boxed()],
            ))
        } else if expected == Type::F32
            && self.ty == Type::Float
            && (matches!(self.expr, Expr::Float(_))
                || matches!(&self.expr,Expr::FloatMul(a,b) if matches!(**a,Expr::Float(-1.0)) && matches!(**b,Expr::Float(_))))
        {
            if matches!(self.expr,Expr::Float(n) if !(n as f32).is_finite()) {
                return Err(at.coded("KSEM1604", "literal outside f32 range"));
            }
            Ok(Expr::Builtin(
                super::Builtin {
                    result: Type::F32,
                    runtime: "to_f32",
                },
                vec![self.boxed()],
            ))
        } else if self.ty == Type::F32 && expected == Type::Float {
            Ok(Expr::Builtin(
                super::Builtin {
                    result: Type::Float,
                    runtime: "to_f64",
                },
                vec![self.expr],
            ))
        } else if let Type::Narrow(width) = expected {
            if self.ty == Type::Any {
                return Ok(Expr::UnboxValue(expected, Box::new(self.expr)));
            }
            if let Type::Narrow(source) = self.ty {
                if width.contains(source) {
                    return Ok(self.expr);
                }
            }
            let literal = match &self.expr {
                Expr::Int(n) => Some(*n),
                Expr::Sub(a, b) if matches!(**a, Expr::Int(0)) => match **b {
                    Expr::Int(n) => n.checked_neg(),
                    _ => None,
                },
                _ => None,
            };
            if let Some(n) = literal {
                if !width.range().contains(&n) {
                    return Err(at.coded(
                        "KSEM1604",
                        format!("integer literal outside {expected} range"),
                    ));
                }
                return Ok(self.expr);
            }
            Err(at.coded(
                "KSEM1505",
                format!("expected {expected}, found {}", self.ty),
            ))
        } else if let Type::Optional(inner) = expected {
            if self.ty == Type::Any {
                Ok(Expr::UnboxValue(expected, Box::new(self.expr)))
            } else if inner.accepts(self.ty) {
                Ok(self.boxed())
            } else {
                Err(at.coded(
                    "KSEM1505",
                    format!("expected {expected}, found {}", self.ty),
                ))
            }
        } else if expected == Type::Num && self.ty.numeric() {
            Ok(self.boxed())
        } else if expected == Type::Array && matches!(self.ty, Type::List(_))
            || expected == Type::Object && matches!(self.ty, Type::Record(_))
        {
            Ok(self.expr)
        } else if expected == Type::Any {
            Ok(self.boxed())
        } else if self.ty == Type::Any {
            Ok(Expr::UnboxValue(expected, Box::new(self.expr)))
        } else {
            Err(at.coded(
                "KSEM1505",
                format!("expected {expected}, found {}", self.ty),
            ))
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
        if matches!(self.ty, Type::U64 | Type::F32 | Type::Bytes)
            || matches!(right.ty, Type::U64 | Type::F32 | Type::Bytes)
        {
            if self.ty != right.ty
                || matches!(op.text, "&&" | "||")
                || self.ty == Type::Bytes && !matches!(op.text, "==" | "!=")
                || self.ty == Type::F32 && op.text == "%"
            {
                return Err(op.coded(
                    "KSEM1602",
                    "unsupported operation or mismatched operand types",
                ));
            }
            let ty = self.ty;
            let mut result =
                Self::new(self.expr, Type::Any).binary(op, Self::new(right.expr, Type::Any))?;
            if result.ty == Type::Any {
                if ty == Type::U64 && op.text == "/" {
                    return Ok(Self::new(
                        Expr::UnboxValue(Type::Float, Box::new(result.expr)),
                        Type::Float,
                    ));
                }
                result.ty = ty;
            }
            return Ok(result);
        }
        if matches!(self.ty, Type::Narrow(_)) || matches!(right.ty, Type::Narrow(_)) {
            if self.ty != right.ty {
                return Err(op.coded("KSEM1602", "fixed-width operands must have the same type"));
            }
            let width = self.ty;
            let result =
                Self::new(self.expr, Type::Int).binary(op, Self::new(right.expr, Type::Int))?;
            return if result.ty == Type::Int {
                Ok(Self::new(
                    Expr::UnboxValue(width, Box::new(result.boxed())),
                    width,
                ))
            } else {
                Ok(result)
            };
        }
        if matches!(op.text, "&&" | "||") {
            let left = Box::new(
                self.require(Type::Bool, op)
                    .map_err(|e| e.with_code("KSEM1601"))?,
            );
            let right = Box::new(
                right
                    .require(Type::Bool, op)
                    .map_err(|e| e.with_code("KSEM1601"))?,
            );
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
                        Type::Array
                            | Type::List(_)
                            | Type::Record(_)
                            | Type::Class(_)
                            | Type::Object
                            | Type::Null
                            | Type::Void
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
            if op.text == "%" && (self.ty != Type::Int || right.ty != Type::Int) {
                return Err(op.coded("KSEM1603", "remainder requires integer operands"));
            }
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
            return Err(op.coded("KSEM1602", "unsupported comparison for these operand types"));
        }
        Ok(Self::new(
            Expr::Compare(
                comparison,
                Box::new(self.expr),
                Box::new(right.expr),
                if self.ty == Type::Int && right.ty == Type::Int {
                    super::IntegerComparison::BothIntegers
                } else {
                    super::IntegerComparison::Other
                },
            ),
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
            value = value
                .binary(op, self.expression(scope, precedence + 1)?)?
                .at(self.site_id(op));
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
            if value.ty == Type::F32 {
                return Ok(Value::new(
                    Expr::Builtin(
                        super::Builtin {
                            result: Type::F32,
                            runtime: "negate_single",
                        },
                        vec![value.expr],
                    ),
                    Type::F32,
                ));
            }
            if let Type::Narrow(width) = value.ty {
                if !width.signed {
                    return Err(token.coded("KSEM1602", "cannot negate an unsigned integer"));
                }
                let ty = value.ty;
                let neg = Expr::Sub(Box::new(Expr::Int(0)), Box::new(value.expr));
                return Ok(Value::new(
                    Expr::UnboxValue(ty, Box::new(Expr::BoxValue(Box::new(neg)))),
                    ty,
                ));
            }
            if value.ty == Type::Float {
                return Ok(Value::new(
                    Expr::FloatMul(Box::new(Expr::Float(-1.0)), Box::new(value.expr)),
                    Type::Float,
                ));
            }
            if matches!(value.ty, Type::Num | Type::Any) {
                let ty = value.ty;
                return Ok(Value::new(
                    Expr::DynamicBinary(
                        BinaryOp::Sub,
                        Box::new(Value::new(Expr::Int(0), Type::Int).boxed()),
                        Box::new(value.expr),
                    ),
                    ty,
                ));
            }
            let value = value.require(Type::Int, token)?;
            return Ok(Value::new(
                Expr::Sub(Box::new(Expr::Int(0)), Box::new(value)),
                Type::Int,
            ));
        }
        if self.take("!") {
            let value = self
                .operand(scope)?
                .require(Type::Bool, token)
                .map_err(|e| e.with_code("KSEM1601"))?;
            return Ok(Value::new(Expr::Not(Box::new(value)), Type::Bool));
        }
        if self.take("(") {
            if self.next_text() == ":" || (self.peek().text == ")" && self.next_text() == "=>") {
                self.cursor -= 1;
                let params = self.parameters()?;
                let result = if self.take(":") {
                    self.type_name()?
                } else {
                    Type::Void
                };
                self.expect("=>")?;
                let closure =
                    self.closure_body(scope, token, &params, result, self.operand_depth)?;
                let signature = self
                    .contracts
                    .signature(params.into_iter().map(|(_, ty)| ty).collect(), result);
                return Ok(Value::new(closure, Type::Func(signature)));
            }
            let value = self.expression(scope, 0)?;
            self.expect(")")?;
            return Ok(value);
        }
        if self.take("new") {
            let object = self.construct(scope)?;
            return Ok(object.at(self.site_id(self.previous())));
        }
        if self.take("super") {
            let call = self.super_call(scope, token)?;
            return Ok(call.at(self.site_id(self.previous())));
        }
        if self.take("self") {
            let id = self
                .owner
                .ok_or_else(|| token.error("self outside a method"))?;
            let binding = scope
                .lookup("self")
                .ok_or_else(|| token.error("self requires an instance receiver"))?;
            return Ok(Value::new(Expr::Local(binding.slot), Type::Class(id)));
        }
        if self.take("await") {
            let operand = self.operand(scope)?;
            let Type::Future(id) = operand.ty else {
                return Ok(operand);
            };
            let result = self.contracts.elements[id];
            let call = Expr::Invoke(Box::new(operand.expr), Vec::new());
            let expr = if result.dynamic() {
                call
            } else {
                Expr::UnboxValue(result, Box::new(call))
            };
            return Ok(Value::new(expr, result).at(self.site_id(token)));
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
            let no = self.value_block(scope)?;
            let ty = self.contracts.merge(vec![yes.ty, no.ty]);
            return Ok(Value::new(
                Expr::If(
                    Box::new(condition),
                    Box::new(self.coerce(yes, ty, token)?),
                    Box::new(self.coerce(no, ty, token)?),
                ),
                ty,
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
            let mut shape = super::interfaces::Record::default();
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
                    let field = self.expression(scope, 0)?;
                    if shape
                        .fields
                        .insert(name.clone(), (field.ty, false))
                        .is_some()
                    {
                        return Err(token.error("duplicate object field"));
                    }
                    fields.push((name, field.boxed()));
                    if self.take("}") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            return Ok(Value::new(
                Expr::Object(fields),
                self.interfaces.literal(shape),
            ));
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
            if let Ok(n) = token.text.parse::<u64>() {
                if n > i64::MAX as u64 {
                    return Ok(Value::new(Expr::Uint(n), Type::U64));
                }
            }
            let int = token
                .text
                .parse()
                .map_err(|_| token.coded("KSEM1604", "integer literal exceeds the u64 range"))?;
            return Ok(Value::new(Expr::Int(int), Type::Int));
        }
        let mut name = if self.peek().text == "any" && self.next_text() == "(" {
            let name = self.peek();
            self.cursor += 1;
            name
        } else {
            self.identifier()?
        };
        if let Some((binding, global)) = self.find_binding(scope, name.text) {
            self.reference_type(name, binding.declaration);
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
        self.reference_function(name);
        if self.current_closure == Some(name.text) {
            return Ok(Value::new(Expr::SelfClosure, Type::Any));
        }
        if self.peek().text == "." {
            self.cursor += 1;
            let member = self.identifier()?;
            if let Some(&id) = self.enums.names.get(name.text) {
                return self.make_variant(scope, id, member);
            }
            if let Some(id) = self.classes.id(name.text) {
                let value = self.static_member(id, member, scope)?;
                return Ok(value.at(self.site_id(self.previous())));
            }
            name.text = crate::namespaces::resolve(name.text, member.text)
                .ok_or_else(|| member.coded("KSEM2404", "unknown builtin namespace member"))?;
        }
        if self.take("(") {
            let args = self.arguments(scope, ")")?;
            let call = self.call(name, args)?;
            return Ok(call.at(self.site_id(self.previous())));
        }
        if let Some((id, signature)) = self.function_id(name.text) {
            return Ok(Value::new(Expr::Function(id), Type::Func(signature)));
        }
        if let Some((id, sig)) = self.builtin_values.get(name.text).copied() {
            return Ok(Value::new(Expr::Function(id), Type::Func(sig)));
        }
        if let Some((runtime, params, result)) = super::builtins::signature(name.text, 0) {
            // Builtin values carry the same stable function identity and checked
            // signature as a named function. Overloads require a direct call.
            if (1..=4).any(|arity| {
                super::builtins::signature(name.text, arity) != Some((runtime, params, result))
            }) {
                return Err(
                    name.error("overloaded builtin value requires an explicit function wrapper")
                );
            }
            let body = Expr::Builtin(
                super::Builtin { runtime, result },
                (0..params.len()).map(Expr::Local).collect(),
            );
            let fid = self.top_function_count + self.extra.len();
            self.extra.push(Some(super::Function {
                name: token.text.into(),
                cells: Default::default(),
                params: params.to_vec(),
                result,
                body: vec![super::Stmt::Return(body)],
            }));
            let sig = self.contracts.signature(params.to_vec(), result);
            self.builtin_values.insert(name.text, (fid, sig));
            return Ok(Value::new(Expr::Function(fid), Type::Func(sig)));
        }
        if self.contracts.aliases.contains_key(name.text) || self.interfaces.contains(name.text) {
            return Err(name.coded("KSEM1504", "type cannot be used as a value"));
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
                let start = self.cursor;
                let mut value = self.expression(scope, 0)?;
                value.argument_start = start;
                args.push(value);
                if self.take(end) {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(args)
    }

    fn array_method(
        &mut self,
        receiver: Value,
        member: Token<'s>,
        args: Vec<Value>,
    ) -> Result<Value, Diagnostic> {
        let canonical = super::builtins::array_method(member.text)
            .ok_or_else(|| member.error("unknown array method"))?;
        let receiver_ty = receiver.ty;
        let mut values = vec![receiver];
        let mut result_ty = None;
        for (index, arg) in args.into_iter().enumerate() {
            if index == 0 && member.text == "map" {
                if let Type::Func(id) = arg.ty {
                    if let Some((_, result)) = self.contracts.signatures.get(id) {
                        result_ty = Some(self.contracts.list(*result));
                    }
                }
            }
            values.push(arg);
        }
        if matches!(
            member.text,
            "push" | "setAt" | "reverse" | "clear" | "filter" | "slice"
        ) || member.text == "concat" && values.iter().all(|value| value.ty == receiver_ty)
        {
            result_ty = Some(receiver_ty);
        }
        let mut call = self.call_builtin(
            Token {
                text: canonical,
                ..member
            },
            values,
        )?;
        if let Some(ty) = result_ty {
            call.ty = ty;
        }
        Ok(call)
    }

    // A dynamic alias can overwrite a statically typed field or array slot.
    // Check representable union arms again when crossing back into typed code.
    fn checked_read(&self, expr: Expr, ty: Type, at: Token<'s>) -> Value {
        let expr = match ty {
            Type::Union(_) => match self.contracts.runtime_arms(ty, at) {
                Ok(arms) => Expr::CheckUnion(arms, Box::new(expr)),
                Err(_) => expr,
            },
            Type::U64 | Type::F32 | Type::Bytes | Type::Num | Type::Optional(_) => {
                Expr::UnboxValue(ty, Box::new(expr))
            }
            _ => expr,
        };
        Value::field(expr, ty)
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
                if matches!(value.ty, Type::Array | Type::List(_)) {
                    self.expect("(")?;
                    let args = self.arguments(scope, ")")?;
                    value = self
                        .array_method(value, member, args)?
                        .at(self.site_id(self.previous()));
                    continue;
                }
                if let Type::Class(id) = value.ty {
                    value = self
                        .member(value, id, member, scope)?
                        .at(self.site_id(self.previous()));
                    continue;
                }
                if let Type::Record(id) = value.ty {
                    let record = &self.interfaces.records[id];
                    let ty = record
                        .methods
                        .get(member.text)
                        .map(|&sig| Type::Func(sig))
                        .or_else(|| record.fields.get(member.text).map(|(t, _)| *t))
                        .ok_or_else(|| member.error("unknown object member"))?;
                    let expr = Expr::Member(Box::new(value.expr), member.text.to_owned());
                    let mut result = self.checked_read(expr, ty, member);
                    result.method = record.methods.contains_key(member.text);
                    value = result.at(self.site_id(member));
                    continue;
                }
                if value.ty == Type::Null {
                    return Err(member.coded("KSEM2401", "cannot read a member from null"));
                }
                if !matches!(value.ty, Type::Object | Type::Any) {
                    return Err(member.error("member access requires an object"));
                }
                value = Value::new(
                    Expr::Member(Box::new(value.expr), member.text.to_owned()),
                    Type::Any,
                )
                .at(self.site_id(member));
            } else if self.take("[") {
                let token = self.peek();
                let key = self.expression(scope, 0)?;
                let index = match value.ty {
                    Type::Bytes | Type::Array | Type::List(_) => key
                        .require(Type::Int, token)
                        .map_err(|e| e.with_code("KSEM2403"))?,
                    Type::Object | Type::Record(_) => key
                        .require(Type::Text, token)
                        .map_err(|e| e.with_code("KSEM2403"))?,
                    Type::Any => key.boxed(),
                    _ => {
                        return Err(token.coded("KSEM2402", "indexing requires an array or object"))
                    }
                };
                self.expect("]")?;
                if value.ty == Type::Bytes {
                    if self.peek().text == "=" {
                        return Err(token.coded("KSEM1505", "bytes are immutable"));
                    }
                    let byte = Type::Narrow(super::scope::Width::parse("u8").unwrap());
                    let read = Expr::Index(Box::new(value.expr), Box::new(index), false);
                    value = Value::new(Expr::UnboxValue(byte, Box::new(read)), byte)
                        .at(self.site_id(token));
                    continue;
                }
                let array = matches!(value.ty, Type::Array | Type::List(_));
                let expr = Expr::Index(Box::new(value.expr), Box::new(index), array);
                let element = match value.ty {
                    Type::List(id) => Some(self.contracts.elements[id]),
                    Type::Record(id) => self.interfaces.records[id]
                        .indexes
                        .first()
                        .map(|&(_, ty)| ty),
                    _ => None,
                };
                if let Some(ty) = element {
                    value = self.checked_read(expr, ty, token);
                } else {
                    value = Value::new(expr, Type::Any);
                }
                value = value.at(self.site_id(self.previous()));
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
                            return Err(at.coded("KSEM1201", "incorrect callable argument count"));
                        }
                        let args = args
                            .into_iter()
                            .zip(sig.0.iter())
                            .map(|(v, ty)| {
                                Ok(Value::new(self.coerce_argument(v, *ty)?, *ty).boxed())
                            })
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
                )
                .at(self.site_id(self.previous()));
            } else {
                return Ok(value);
            }
        }
    }
}
