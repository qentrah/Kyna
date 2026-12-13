use super::lexer::{decode_string, Token};
use super::literals::{Literal, LiteralValue};
use super::parser::Parser;
use super::scope::{Scope, Type};
use super::{BinaryOp, Comparison, Diagnostic, Expr};
use std::ops::Range;

pub(super) struct Value {
    pub expr: Expr,
    pub ty: Type,
    pub field_type: Option<Type>,
    pub method: bool,
    pub literal: Option<Literal>,
    pub(super) tokens: Range<usize>,
}

impl Value {
    pub(super) fn new(expr: Expr, ty: Type) -> Self {
        Self {
            expr,
            ty,
            field_type: None,
            method: false,
            literal: None,
            tokens: 0..0,
        }
    }

    fn literal_value(&mut self) -> LiteralValue {
        LiteralValue {
            ty: self.ty,
            tokens: self.tokens.clone(),
            literal: self.literal.take(),
        }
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
        if self.ty == expected {
            Ok(self.expr)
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
        let start = self.cursor;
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
        // A parenthesized value already has the inner expression's range.
        if value.tokens.is_empty() {
            value.tokens = start..self.cursor;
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
            if self.peek().text == ")" && self.next_text() == "=>" {
                self.cursor += 2;
                let closure =
                    self.closure_body(scope, token, &[], Type::Void, self.operand_depth)?;
                let signature = self.contracts.signature(Vec::new(), Type::Void);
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
            // Array elements are sibling expressions. Charge the brackets to
            // the parent, give each item its own budget and keep nesting depth.
            let parent = self.cursor - self.expression_start;
            let mut items = Vec::new();
            if !self.take("]") {
                loop {
                    items.push(self.statement_expression(scope)?);
                    if self.take("]") {
                        break;
                    }
                    self.expect(",")?;
                }
                self.expression_start = self.cursor - parent - 1;
            }
            let ty = items
                .first()
                .map(|v| v.ty)
                .filter(|ty| items.iter().all(|item| item.ty == *ty))
                .map(|t| self.contracts.list(t))
                .unwrap_or(Type::Array);
            let mut elements = Vec::with_capacity(items.len());
            let values = items
                .into_iter()
                .map(|mut item| {
                    elements.push(item.literal_value());
                    item.boxed()
                })
                .collect();
            let mut value = Value::new(Expr::Array(values), ty);
            value.literal = Some(Literal::Array(elements));
            return Ok(value);
        }
        if self.take("{") {
            let mut shape = super::interfaces::Record::default();
            let mut fields = Vec::new();
            let mut members = Vec::new();
            if !self.take("}") {
                loop {
                    let key = self.cursor;
                    let token = self.peek();
                    let name = if token.text.starts_with('"') {
                        self.cursor += 1;
                        decode_string(token.text)
                    } else {
                        self.identifier()?.text.to_owned()
                    };
                    self.expect(":")?;
                    let mut field = self.expression(scope, 0)?;
                    if shape
                        .fields
                        .insert(name.clone(), (field.ty, false))
                        .is_some()
                    {
                        return Err(token.error("duplicate object field"));
                    }
                    members.push((key, field.literal_value()));
                    fields.push((name, field.boxed()));
                    if self.take("}") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            let mut value = Value::new(Expr::Object(fields), self.interfaces.literal(shape));
            value.literal = Some(Literal::Object(members));
            return Ok(value);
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
            let int = token.text.parse().map_err(|_| {
                token.coded("KSEM1604", "integer literal outside signed 64-bit range")
            })?;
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
            if let Type::Optional(inner) = binding.ty {
                if !global && scope.present(binding.slot) {
                    let ty = inner.ty();
                    return Ok(Value::new(Expr::UnboxValue(ty, Box::new(expr)), ty));
                }
            }
            let ty = self
                .successful
                .iter()
                .rev()
                .find(|(offset, _)| *offset == binding.declaration)
                .map_or(binding.ty, |(_, ty)| *ty);
            return Ok(Value::new(expr, ty));
        }
        if self.current_closure == Some(name.text) {
            return Ok(Value::new(Expr::SelfClosure, Type::Any));
        }
        let bundled = self.bundled.get(name.text).copied();
        if bundled.is_none() {
            self.reference_function(name);
        }
        let mut builtin_at = name;
        if let Some(namespace) = bundled {
            if !self.take(".") {
                return Err(name.coded("K4004", "expected a bundled namespace member"));
            }
            let member = self.identifier()?;
            let canonical =
                super::builtins::bundled_member(namespace, member.text).ok_or_else(|| {
                    member.coded(
                        "KSEM2404",
                        format!(
                            "bundled library 'std::{namespace}' has no member '{}'",
                            member.text
                        ),
                    )
                })?;
            if self.peek().text == "=" {
                return Err(member.coded("K4003", "cannot assign to an imported binding"));
            }
            builtin_at = member;
            name = Token {
                text: canonical,
                ..member
            };
        } else if self.peek().text == "." {
            self.cursor += 1;
            let member = self.identifier()?;
            if let Some(id) = self.classes.id(name.text) {
                let value = self.static_member(id, member, scope)?;
                return Ok(value.at(self.site_id(self.previous())));
            }
            builtin_at = member;
            name.text = super::builtins::namespace_builtin(name.text, member.text)
                .ok_or_else(|| member.coded("KSEM2404", "unknown builtin namespace member"))?;
        }
        if self.take("(") {
            let args = self.arguments(scope, ")")?;
            let call = if bundled.is_some()
                || super::builtins::uses_argument_spans(name.text) && builtin_at.text != name.text
            {
                self.call_builtin_at(name, args, builtin_at)?
            } else {
                self.call(name, args)?
            };
            return Ok(call.at(self.site_id(self.previous())));
        }
        if let Some((id, signature)) = self.function_id(name.text).filter(|_| bundled.is_none()) {
            return Ok(Value::new(Expr::Function(id), Type::Func(signature)));
        }
        if let Some((id, sig)) = self.builtin_values.get(name.text).copied() {
            return Ok(Value::new(Expr::Function(id), Type::Func(sig)));
        }
        if let Some((runtime, params, result)) = super::builtins::signature(name.text, 0) {
            // Builtin values carry the same stable function identity and checked
            // signature as a named function. Overloads require a direct call.
            if super::builtins::math_overload(name.text).is_some()
                || (1..=4).any(|arity| {
                    super::builtins::signature(name.text, arity) != Some((runtime, params, result))
                })
            {
                return Err(if bundled.is_some()
                    || super::builtins::math_overload(name.text).is_some()
                {
                    builtin_at
                } else {
                    name
                }
                .error("overloaded builtin value requires an explicit function wrapper"));
            }
            let body = Expr::Builtin(
                super::Builtin { runtime },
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
                args.push(self.expression(scope, 0)?);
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
        values.extend(args);
        let preserves_receiver = matches!(
            member.text,
            "push" | "setAt" | "reverse" | "clear" | "slice"
        ) || member.text == "concat"
            && values.iter().all(|value| value.ty == receiver_ty);
        // The internal callee can be longer than the source member. Keep the
        // original token for diagnostics even for zero-argument calls.
        let mut call = self.call_builtin_at(
            Token {
                text: canonical,
                ..member
            },
            values,
            member,
        )?;
        if preserves_receiver {
            call.ty = receiver_ty;
        }
        Ok(call)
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
                    let optional = record
                        .fields
                        .get(member.text)
                        .is_some_and(|(_, optional)| *optional);
                    let (expr, read_ty) = if optional {
                        (
                            Expr::OptionalMember(Box::new(value.expr), member.text.to_owned()),
                            self.contracts.nullable(ty),
                        )
                    } else {
                        (
                            Expr::Member(Box::new(value.expr), member.text.to_owned()),
                            ty,
                        )
                    };
                    let mut result = Value::new(
                        if !read_ty.dynamic() || optional && matches!(read_ty, Type::Optional(_)) {
                            Expr::UnboxValue(read_ty, Box::new(expr))
                        } else {
                            expr
                        },
                        read_ty,
                    );
                    result.method = record.methods.contains_key(member.text);
                    result.field_type = Some(ty);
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
                    Type::Array | Type::List(_) => key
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
                let array = matches!(value.ty, Type::Array | Type::List(_));
                let expr = Expr::Index(Box::new(value.expr), Box::new(index), array);
                if let Type::List(id) = value.ty {
                    let ty = self.contracts.elements[id];
                    let mut item = Value::new(
                        if ty.dynamic() && !matches!(ty, Type::Num | Type::Optional(_)) {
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
                            .zip(&sig.0)
                            .map(|(v, ty)| {
                                Ok(Value::new(
                                    self.coerce(v, *ty, at)
                                        .map_err(|e| e.with_code("KSEM1202"))?,
                                    *ty,
                                )
                                .boxed())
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
