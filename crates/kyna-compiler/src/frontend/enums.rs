//! Closed tagged sums. The compiler owns both the tag and payload layout.
use super::expressions::Value;
use super::lexer::Token;
use super::parser::Parser;
use super::scope::Scope;
use super::{Diagnostic, Expr, Stmt, Type};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Enums<'s> {
    pub names: HashMap<&'s str, usize>,
    pub definitions: Vec<(&'s str, HashMap<&'s str, Vec<Type>>)>,
}

impl<'s> Parser<'s> {
    pub(super) fn enum_declaration(&mut self) -> Result<(), Diagnostic> {
        let name = self.identifier()?;
        let id = self.enums.definitions.len();
        if self.classes.id(name.text).is_some()
            || self.interfaces.contains(name.text)
            || self.contracts.aliases.contains_key(name.text)
            || self.enums.names.insert(name.text, id).is_some()
        {
            return Err(name.coded("KSEM1102", "duplicate type declaration"));
        }
        self.expect("{")?;
        let mut variants = HashMap::new();
        while !self.take("}") {
            let variant = self.identifier()?;
            let mut fields = vec![];
            if self.take("(") && !self.take(")") {
                loop {
                    let ty = self.type_name()?;
                    if ty == Type::Void {
                        return Err(variant.error("void is not an enum payload"));
                    }
                    fields.push(ty);
                    if self.take(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            if variants.insert(variant.text, fields).is_some() {
                return Err(variant.coded("KSEM1102", "duplicate enum variant"));
            }
            if self.take("}") {
                break;
            }
            self.expect(",")?;
        }
        if variants.is_empty() {
            return Err(name.error("an enum requires a variant"));
        }
        self.enums.definitions.push((name.text, variants));
        Ok(())
    }

    fn variant(&self, id: usize, tag: Token<'s>) -> Result<Vec<Type>, Diagnostic> {
        self.enums.definitions[id]
            .1
            .get(tag.text)
            .cloned()
            .ok_or_else(|| tag.coded("KSEM1404", "unknown enum variant"))
    }

    pub(super) fn make_variant(
        &mut self,
        scope: &mut Scope<'s>,
        id: usize,
        tag: Token<'s>,
    ) -> Result<Value, Diagnostic> {
        let types = self.variant(id, tag)?;
        self.expect("(")?;
        let args = self.arguments(scope, ")")?;
        if args.len() != types.len() {
            return Err(tag.coded("KSEM1201", "incorrect variant payload count"));
        }
        let mut fields = vec![(
            "tag".into(),
            Value::new(Expr::Text(tag.text.into()), Type::Text).boxed(),
        )];
        for (i, (arg, ty)) in args.into_iter().zip(types).enumerate() {
            fields.push((
                i.to_string(),
                Value::new(self.coerce_argument(arg, ty)?, ty).boxed(),
            ));
        }
        Ok(Value::new(Expr::Object(fields), Type::Enum(id)))
    }

    pub(super) fn match_enum(
        &mut self,
        scope: &mut Scope<'s>,
        subject: Value,
        id: usize,
        start: Token<'s>,
    ) -> Result<Value, Diagnostic> {
        let slot = self.temp();
        let mut arms = Vec::new();
        let mut covered = HashSet::new();
        let mut fallback = None;
        while !self.take("}") {
            let at = self.peek();
            if fallback.is_some() || covered.len() == self.enums.definitions[id].1.len() {
                return Err(at.coded("KSEM1402", "unreachable enum arm"));
            }
            if self.take("_") {
                self.expect("=>")?;
                fallback = Some(self.expression(scope, 0)?);
                self.expect(";")?;
                continue;
            }
            self.expect(self.enums.definitions[id].0)?;
            self.expect(".")?;
            let tag = self.identifier()?;
            let types = self.variant(id, tag)?;
            if !covered.insert(tag.text) {
                return Err(tag.coded("KSEM1403", "duplicate enum variant pattern"));
            }
            self.expect("(")?;
            scope.enter();
            let mut bindings = Vec::new();
            for (i, ty) in types.into_iter().enumerate() {
                if i > 0 {
                    self.expect(",")?;
                }
                let name = self.identifier()?;
                if name.text == "_" {
                    continue;
                }
                let local = scope.bind(name, ty, false)?;
                self.declare_type(name, ty, "pattern");
                let field = Expr::Member(Box::new(Expr::Local(slot)), i.to_string());
                bindings.push(Stmt::Let(local, Value::field(field, ty).expr));
            }
            self.expect(")")?;
            self.expect("=>")?;
            let result = self.expression(scope, 0)?;
            self.expect(";")?;
            scope.leave();
            let body = Value::new(Expr::Block(bindings, Box::new(result.expr)), result.ty);
            let field = Expr::Member(Box::new(Expr::Local(slot)), "tag".into());
            let test = Value::field(field, Type::Text).binary(
                Token { text: "==", ..tag },
                Value::new(Expr::Text(tag.text.into()), Type::Text),
            )?;
            arms.push((test.expr, body));
        }
        if covered.len() == self.enums.definitions[id].1.len() {
            fallback = arms.pop().map(|(_, arm)| arm);
        }
        let last = fallback
            .ok_or_else(|| start.coded("KSEM1401", "match does not cover every enum variant"))?;
        let ty = self.contracts.merge(
            arms.iter()
                .map(|(_, arm)| arm.ty)
                .chain(std::iter::once(last.ty))
                .collect(),
        );
        let mut body = self.coerce(last, ty, start)?;
        for (test, arm) in arms.into_iter().rev() {
            body = Expr::If(
                Box::new(test),
                Box::new(self.coerce(arm, ty, start)?),
                Box::new(body),
            );
        }
        Ok(Value::new(
            Expr::Block(vec![Stmt::Let(slot, subject.expr)], Box::new(body)),
            ty,
        ))
    }
}
