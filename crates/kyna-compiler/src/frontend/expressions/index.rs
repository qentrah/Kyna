//! Index checks and the write contract for a subscript.
use super::{Diagnostic, Expr, Parser, Scope, Type, Value};

impl<'s> Parser<'s> {
    pub(super) fn subscript(
        &mut self,
        mut value: Value,
        scope: &mut Scope<'s>,
    ) -> Result<Value, Diagnostic> {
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
            _ => return Err(token.coded("KSEM2402", "indexing requires an array or object")),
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
        Ok(value)
    }
}
