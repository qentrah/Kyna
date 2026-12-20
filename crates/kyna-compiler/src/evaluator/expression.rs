use super::*;
use crate::frontend::{BinaryOp, Comparison};
impl Frame<'_> {
    pub(super) fn expr(&mut self, expr: &Expr) -> Eval<Value> {
        use Expr::*;
        Ok(match expr {
            At(_, inner) => self.expr(inner)?,
            Uint(v) => Value::Uint(*v),
            Int(v) => (*v).into(),
            Float(v) => rt::Float(*v).into(),
            Bool(v) => (*v).into(),
            Text(s) => Value::Text(s.as_str().into()),
            Char(c) => (*c).into(),
            Null => rt::Null.into(),
            Local(i) => self.locals[i].get(),
            Global(i) => self.globals.get(*i),
            Block(body, e) => {
                self.statements(body)?;
                self.expr(e)?
            }
            SelfClosure => self.this.clone(),
            Function(i) => self.function(*i),
            Closure(f, captures) => {
                let locals: Locals = captures
                    .iter()
                    .map(|(outer, inner)| (*inner, self.locals[outer].clone()))
                    .collect();
                let roots = locals.values().map(Capture::id).collect();
                let p = self.program.clone();
                let f = f.clone();
                self.globals
                    .session_closure(f.params.len(), roots, move |this, g, d, args| {
                        let mut nested = Frame::new(p.clone(), g, d);
                        nested.this = this.clone();
                        nested.locals = locals.clone();
                        nested.call(&f, args)
                    })
            }
            BoxValue(e) => self.expr(e)?,
            CheckUnion(arms, e) => rt::coerce_union(self.expr(e)?, arms),
            UnboxValue(t, e) => checked(*t, self.expr(e)?),
            Array(items) => rt::array(self.arguments(items)?).into(),
            Object(fields) => rt::object(self.fields(fields)?).into(),
            Instance(name, fields, methods) => {
                let methods = methods
                    .iter()
                    .map(|(key, id)| (key.as_str(), self.function(*id)))
                    .collect();
                rt::instance(name, self.fields(fields)?, methods).into()
            }
            Index(x, i, _) => rt::index(self.expr(x)?, self.expr(i)?),
            OptionalMember(x, k) => rt::optional_member(self.expr(x)?, k),
            Member(x, k) => rt::member(self.expr(x)?, k),
            If(c, yes, no) => {
                if rt::coerce::<bool>(self.expr(c)?) {
                    self.expr(yes)?
                } else {
                    self.expr(no)?
                }
            }
            And(a, b) => {
                (rt::coerce::<bool>(self.expr(a)?) && rt::coerce::<bool>(self.expr(b)?)).into()
            }
            Or(a, b) => {
                (rt::coerce::<bool>(self.expr(a)?) || rt::coerce::<bool>(self.expr(b)?)).into()
            }
            Not(e) => (!rt::coerce::<bool>(self.expr(e)?)).into(),
            ToFloat(e) => rt::as_float(&self.expr(e)?).into(),
            ArgInt(e) => rt::argument_int(rt::coerce(self.expr(e)?)).into(),
            Call(i, operands) => {
                let args = self.arguments(operands)?;
                let mut nested = Frame::new(self.program.clone(), self.globals, self.depth + 1);
                nested.call_index(*i, args)
            }
            Defer(f, operands) => {
                let f = self.expr(f)?;
                rt::defer_call(self.globals, f, self.arguments(operands)?)
            }
            Invoke(f, operands) => {
                let f = self.expr(f)?;
                rt::invoke(self.globals, f, self.depth + 1, self.arguments(operands)?)
            }
            Builtin(b, operands) => builtins::invoke(
                b.runtime,
                self.globals,
                self.depth,
                self.arguments(operands)?,
            ),
            Add(a, b) | FloatAdd(a, b) | Concat(a, b) => {
                rt::dynamic_add(self.expr(a)?, self.expr(b)?)
            }
            Sub(a, b) | FloatSub(a, b) => rt::dynamic_sub(self.expr(a)?, self.expr(b)?),
            Mul(a, b) | FloatMul(a, b) => rt::dynamic_mul(self.expr(a)?, self.expr(b)?),
            Div(a, b) => rt::dynamic_div(self.expr(a)?, self.expr(b)?),
            Rem(a, b) => rt::dynamic_rem(self.expr(a)?, self.expr(b)?),
            Compare(op, a, b, _) => compare(*op, self.expr(a)?, self.expr(b)?),
            DynamicBinary(op, a, b) => {
                let a = self.expr(a)?;
                let b = self.expr(b)?;
                match op {
                    BinaryOp::Add => rt::dynamic_add(a, b),
                    BinaryOp::Sub => rt::dynamic_sub(a, b),
                    BinaryOp::Mul => rt::dynamic_mul(a, b),
                    BinaryOp::Div => rt::dynamic_div(a, b),
                    BinaryOp::Rem => rt::dynamic_rem(a, b),
                    BinaryOp::Compare(c) => compare(*c, a, b),
                }
            }
        })
    }
    fn fields(&mut self, fields: &[(String, Expr)]) -> Eval<Vec<(rt::Text, Value)>> {
        fields
            .iter()
            .map(|(k, e)| Ok((k.as_str().into(), self.expr(e)?)))
            .collect()
    }
}
fn compare(c: Comparison, a: Value, b: Value) -> Value {
    (match c {
        Comparison::Eq => a == b,
        Comparison::Ne => a != b,
        Comparison::Lt => a < b,
        Comparison::Le => a <= b,
        Comparison::Gt => a > b,
        Comparison::Ge => a >= b,
    })
    .into()
}
