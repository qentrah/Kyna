use super::*;
impl<'s> Parser<'s> {
    pub(super) fn can_access(&self, owner: usize, access: Access) -> bool {
        match access {
            Access::Public => true,
            Access::Private => self.owner == Some(owner),
            Access::Protected => self
                .owner
                .is_some_and(|cls| self.classes.is_subclass(cls, owner)),
        }
    }

    pub(in crate::frontend) fn construct(
        &mut self,
        scope: &mut Scope<'s>,
    ) -> Result<Value, Diagnostic> {
        let name = self.identifier()?;
        let id = self.class_reference(name, 0)?;
        let class = &self.classes.classes[id];
        if !class.defined {
            return Err(name.error("class must be defined before construction"));
        }
        if class.abstract_class {
            return Err(name.error("cannot instantiate abstract class"));
        }
        let fields = class
            .field_order
            .iter()
            .map(|&s| (s.to_owned(), class.fields[s].initial.clone()))
            .collect();
        let methods = class
            .methods
            .iter()
            .filter(|(name, method)| {
                **name != "init" && !method.static_method && !method.abstract_method
            })
            .map(|(name, m)| ((*name).to_owned(), m.id))
            .collect();
        let init = class.methods.get("init").cloned();
        self.expect("(")?;
        let args = self.arguments(scope, ")")?;
        let slot = self.temp();
        let mut stmts = vec![Stmt::Let(
            slot,
            Expr::Instance(name.text.to_owned(), fields, methods),
        )];
        if let Some(init) = init {
            if !self.can_access(init.owner, init.access) {
                return Err(name.error("inaccessible constructor"));
            }
            let mut typed = vec![Expr::Local(slot)];
            let values = self.method_args(&init, args, name)?;
            let original = &self.classes.classes[init.owner].methods["init"];
            for ((value, (_, ty)), (_, formal)) in
                values.into_iter().zip(&init.params).zip(&original.params)
            {
                typed.push(if matches!(formal, Type::Parameter(_)) {
                    Value::new(value, *ty).boxed()
                } else {
                    value
                });
            }
            stmts.push(Stmt::Eval(Expr::Call(init.id, typed)));
        } else if !args.is_empty() {
            return Err(name.error("default constructor takes no arguments"));
        }
        Ok(Value::new(
            Expr::Block(stmts, Box::new(Expr::Local(slot))),
            Type::Class(id),
        ))
    }

    pub(super) fn method_args(
        &self,
        method: &Method<'s>,
        args: Vec<Value>,
        name: Token<'s>,
    ) -> Result<Vec<Expr>, Diagnostic> {
        if method.params.len() != args.len() {
            return Err(name.error("incorrect method argument count"));
        }
        args.into_iter()
            .zip(&method.params)
            .map(|(v, (_, ty))| self.coerce_argument(v, *ty))
            .collect()
    }

    pub(in crate::frontend) fn member(
        &mut self,
        receiver: Value,
        id: usize,
        name: Token<'s>,
        scope: &mut Scope<'s>,
    ) -> Result<Value, Diagnostic> {
        let class = &self.classes.classes[id];
        let member = Expr::Member(Box::new(receiver.expr), name.text.to_owned());
        if let Some(field) = class.fields.get(name.text) {
            if field.global.is_some() {
                return Err(name.error("static field requires class receiver"));
            }
            if !self.can_access(field.owner, field.access) {
                return Err(name.error("inaccessible field"));
            }
            return Ok(field.value(member));
        }
        let method = class
            .methods
            .get(name.text)
            .cloned()
            .ok_or_else(|| name.error("unknown class member"))?;
        if method.static_method {
            return Err(name.error("static method requires class receiver"));
        }
        if !self.can_access(method.owner, method.access) {
            return Err(name.error("inaccessible method"));
        }
        if !self.take("(") {
            let signature = self.contracts.signature(
                method.params.iter().map(|(_, ty)| *ty).collect(),
                method.result,
            );
            let mut value = Value::new(member, Type::Func(signature));
            value.method = true;
            return Ok(value);
        }
        let values = self.arguments(scope, ")")?;
        let args = self
            .method_args(&method, values, name)?
            .into_iter()
            .zip(&method.params)
            .map(|(expr, (_, ty))| Value::new(expr, *ty).boxed())
            .collect();
        let call = Expr::Invoke(Box::new(member), args);
        if method.result.dynamic() {
            Ok(Value::new(call, method.result))
        } else {
            Ok(Value::new(
                Expr::UnboxValue(method.result, Box::new(call)),
                method.result,
            ))
        }
    }

    pub(in crate::frontend) fn static_member(
        &mut self,
        id: usize,
        name: Token<'s>,
        scope: &mut Scope<'s>,
    ) -> Result<Value, Diagnostic> {
        let class = &self.classes.classes[id];
        if let Some(f) = class.fields.get(name.text) {
            let id = f
                .global
                .ok_or_else(|| name.error("instance field requires an instance receiver"))?;
            if !self.can_access(f.owner, f.access) {
                return Err(name.error("inaccessible static field"));
            }
            return Ok(f.value(Expr::Global(id)));
        }
        let m = class
            .methods
            .get(name.text)
            .cloned()
            .ok_or_else(|| name.error("unknown static member"))?;
        if !m.static_method || !self.can_access(m.owner, m.access) {
            return Err(name.error("inaccessible static method"));
        }
        if self.take("(") {
            let args = self.arguments(scope, ")")?;
            return Ok(Value::new(
                Expr::Call(m.id, self.method_args(&m, args, name)?),
                m.result,
            ));
        }
        let sig = self
            .contracts
            .signature(m.params.iter().map(|(_, t)| *t).collect(), m.result);
        let mut value = Value::new(Expr::Function(m.id), Type::Func(sig));
        value.method = true;
        Ok(value)
    }

    pub(in crate::frontend) fn super_call(
        &mut self,
        scope: &mut Scope<'s>,
        at: Token<'s>,
    ) -> Result<Value, Diagnostic> {
        let base = self
            .owner
            .and_then(|id| self.classes.classes[id].parent)
            .ok_or_else(|| at.error("super requires a parent class"))?;
        self.expect(".")?;
        let name = self.identifier()?;
        let method = self.classes.classes[base]
            .methods
            .get(name.text)
            .cloned()
            .ok_or_else(|| name.error("unknown parent method"))?;
        if method.abstract_method
            || method.static_method
            || scope.lookup("self").is_none()
            || !self.can_access(method.owner, method.access)
        {
            return Err(name.error("inaccessible parent method"));
        }
        self.expect("(")?;
        let args = self.arguments(scope, ")")?;
        let mut params = vec![Expr::Local(scope.lookup("self").unwrap().slot)];
        params.extend(self.method_args(&method, args, name)?);
        Ok(Value::new(Expr::Call(method.id, params), method.result))
    }
}
