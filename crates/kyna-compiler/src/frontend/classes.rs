//! Nominal class declarations, constructor lowering, and virtual/super method calls.
use super::expressions::Value;
use super::lexer::Token;
use super::parser::{always_returns, Parser};
use super::scope::Scope;
use super::{Diagnostic, Expr, Function, Stmt, Type};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Private,
    Protected,
    Public,
}

#[derive(Clone)]
struct Method<'s> {
    owner: usize,
    id: usize,
    access: Access,
    params: Vec<(Token<'s>, Type)>,
    result: Type,
    body_start: usize,
}

#[derive(Clone)]
struct Field {
    owner: usize,
    ty: Type,
    access: Access,
}

#[derive(Clone, Default)]
struct Class<'s> {
    parent: Option<usize>,
    fields: BTreeMap<&'s str, Field>,
    methods: BTreeMap<&'s str, Method<'s>>,
    defined: bool,
}

#[derive(Default)]
pub(super) struct Classes<'s> {
    names: HashMap<&'s str, usize>,
    classes: Vec<Class<'s>>,
    pub interfaces: HashMap<&'s str, Vec<(&'s str, Type)>>,
}

impl<'s> Classes<'s> {
    pub fn collect(tokens: &[Token<'s>]) -> Result<Self, Diagnostic> {
        let mut declarations = Self::default();
        for pair in tokens.windows(2) {
            if pair[0].text == "class" {
                let id = declarations.classes.len();
                if declarations.names.insert(pair[1].text, id).is_some() {
                    return Err(pair[1].error("duplicate class declaration"));
                }
                declarations.classes.push(Class::default());
            }
        }
        Ok(declarations)
    }
    pub fn id(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }
    pub(super) fn is_subclass(&self, id: usize, ancestor: usize) -> bool {
        let mut current = Some(id);
        while let Some(cls) = current {
            if cls == ancestor {
                return true;
            }
            current = self.classes[cls].parent;
        }
        false
    }
}

impl<'s> Parser<'s> {
    pub(super) fn interface_declaration(&mut self) -> Result<(), Diagnostic> {
        let name = self.name()?;
        if self.classes.interfaces.contains_key(name.text) || self.classes.id(name.text).is_some() {
            return Err(name.error("duplicate type declaration"));
        }
        let mut fields = Vec::new();
        self.expect("{")?;
        while !self.take("}") {
            let field = self.name()?;
            if fields.iter().any(|(name, _)| *name == field.text) {
                return Err(field.error("duplicate interface field"));
            }
            self.expect(":")?;
            fields.push((field.text, self.type_name()?));
            self.expect(";")?;
        }
        self.classes.interfaces.insert(name.text, fields);
        Ok(())
    }

    pub(super) fn class_declaration(&mut self) -> Result<(), Diagnostic> {
        let name = self.name()?;
        let id = self.classes.id(name.text).expect("class was indexed");
        let mut class = if self.take("extends") {
            let parent = self.name()?;
            let base = self
                .classes
                .id(parent.text)
                .ok_or_else(|| parent.error("unknown parent class"))?;
            if !self.classes.classes[base].defined {
                return Err(parent.error("parent class must be defined before its subclass"));
            }
            let mut class = self.classes.classes[base].clone();
            class.parent = Some(base);
            class
        } else {
            Class::default()
        };
        let mut contracts = Vec::new();
        if self.take("implements") {
            loop {
                contracts.push(self.name()?);
                if !self.take(",") {
                    break;
                }
            }
        }
        self.expect("{")?;
        while !self.take("}") {
            let mut access = Access::Private;
            let mut overriding = false;
            loop {
                match self.peek().text {
                    "public" => access = Access::Public,
                    "private" => access = Access::Private,
                    "protected" => access = Access::Protected,
                    "override" => overriding = true,
                    _ => break,
                }
                self.cursor += 1;
            }
            let is_method = self.take("fn") || self.take("func");
            if is_method || self.peek().text == "init" {
                let method_name = if is_method {
                    self.name()?
                } else {
                    let token = self.peek();
                    self.cursor += 1;
                    token
                };
                let params = self.parameters()?;
                let result = if self.take(":") {
                    self.type_name()?
                } else {
                    self.inferred_result()?
                };
                if method_name.text == "init" && result != Type::Void {
                    return Err(method_name.error("constructor must return void"));
                }
                if class.fields.contains_key(method_name.text) {
                    return Err(method_name.error("method conflicts with field"));
                }
                if let Some(previous) = class.methods.get(method_name.text) {
                    if previous.owner == id {
                        return Err(method_name.error("duplicate method"));
                    }
                    if method_name.text != "init"
                        && (!overriding
                            || previous
                                .params
                                .iter()
                                .map(|(_, t)| t)
                                .ne(params.iter().map(|(_, t)| t))
                            || result != previous.result)
                    {
                        return Err(
                            method_name.error("override requires a matching base method signature")
                        );
                    }
                } else if overriding {
                    return Err(method_name.error("no base method to override"));
                }
                let fid = self.top_function_count + self.extra.len();
                self.extra.push(None);
                let body_start = self.cursor;
                self.skip_body()?;
                class.methods.insert(
                    method_name.text,
                    Method {
                        owner: id,
                        id: fid,
                        params,
                        result,
                        access,
                        body_start,
                    },
                );
            } else {
                let field = self.name()?;
                self.expect(":")?;
                let ty = self.type_name()?;
                self.expect(";")?;
                if class.methods.contains_key(field.text)
                    || class
                        .fields
                        .insert(
                            field.text,
                            Field {
                                owner: id,
                                ty,
                                access,
                            },
                        )
                        .is_some()
                {
                    return Err(field.error("duplicate class member"));
                }
            }
        }
        for contract in contracts {
            let fields = self
                .classes
                .interfaces
                .get(contract.text)
                .ok_or_else(|| contract.error("unknown interface"))?;
            for (field, ty) in fields {
                if !matches!(class.fields.get(field), Some(f) if f.ty==*ty && f.access==Access::Public)
                {
                    return Err(name.error(format!("missing public interface field {field}")));
                }
            }
        }
        let end = self.cursor;
        class.defined = true;
        self.classes.classes[id] = class.clone();
        self.owner = Some(id);
        for method in class.methods.values().filter(|m| m.owner == id) {
            self.cursor = method.body_start;
            self.result = Some(method.result);
            let main_cells = std::mem::take(&mut self.cells);
            let mut locals = Scope::default();
            locals.bind(
                Token {
                    text: "self",
                    ..name
                },
                Type::Class(id),
                false,
            )?;
            for (param, ty) in &method.params {
                locals.bind(*param, *ty, false)?;
            }
            let body = self.block(&mut locals, true, 0)?;
            if method.result != Type::Void && !always_returns(&body) {
                return Err(name.error("method requires a return value on every path"));
            }
            let params = std::iter::once(Type::Class(id))
                .chain(method.params.iter().map(|(_, ty)| *ty))
                .collect();
            self.extra[method.id - self.top_function_count] = Some(Function {
                cells: std::mem::replace(&mut self.cells, main_cells),
                params,
                result: method.result,
                body,
            });
        }
        self.result = None;
        self.owner = None;
        self.cursor = end;
        Ok(())
    }

    pub(super) fn skip_body(&mut self) -> Result<(), Diagnostic> {
        self.expect("{")?;
        let mut depth = 1;
        while depth > 0 {
            match self.peek().text {
                "" => return Err(self.peek().error("unterminated method body")),
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => {}
            }
            self.cursor += 1;
        }
        Ok(())
    }

    fn can_access(&self, owner: usize, access: Access) -> bool {
        match access {
            Access::Public => true,
            Access::Private => self.owner == Some(owner),
            Access::Protected => self
                .owner
                .is_some_and(|cls| self.classes.is_subclass(cls, owner)),
        }
    }

    pub(super) fn construct(&mut self, scope: &mut Scope<'s>) -> Result<Value, Diagnostic> {
        let name = self.name()?;
        let id = self
            .classes
            .id(name.text)
            .ok_or_else(|| name.error("unknown class"))?;
        let class = &self.classes.classes[id];
        if !class.defined {
            return Err(name.error("class must be defined before construction"));
        }
        let fields = class
            .fields
            .keys()
            .map(|s| ((*s).to_owned(), Expr::BoxValue(Box::new(Expr::Null))))
            .collect();
        let methods = class
            .methods
            .iter()
            .filter(|(name, _)| **name != "init")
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
            typed.extend(self.method_args(&init, args, name)?);
            stmts.push(Stmt::Eval(Expr::Call(init.id, typed)));
        } else if !args.is_empty() {
            return Err(name.error("default constructor takes no arguments"));
        }
        Ok(Value::new(
            Expr::Block(stmts, Box::new(Expr::Local(slot))),
            Type::Class(id),
        ))
    }

    fn method_args(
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
            .map(|(v, (_, ty))| self.coerce(v, *ty, name))
            .collect()
    }

    pub(super) fn member(
        &mut self,
        receiver: Value,
        id: usize,
        name: Token<'s>,
        scope: &mut Scope<'s>,
    ) -> Result<Value, Diagnostic> {
        let class = &self.classes.classes[id];
        let member = Expr::Member(Box::new(receiver.expr), name.text.to_owned());
        if let Some(field) = class.fields.get(name.text) {
            if !self.can_access(field.owner, field.access) {
                return Err(name.error("inaccessible field"));
            }
            // Preserve the null value of an uninitialized field at runtime.
            let mut value = Value::new(member, Type::Any);
            value.field_type = Some(field.ty);
            return Ok(value);
        }
        let method = class
            .methods
            .get(name.text)
            .cloned()
            .ok_or_else(|| name.error("unknown class member"))?;
        if !self.can_access(method.owner, method.access) {
            return Err(name.error("inaccessible method"));
        }
        if !self.take("(") {
            let mut value = Value::new(member, Type::Any);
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

    pub(super) fn super_call(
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
        if !self.can_access(method.owner, method.access) {
            return Err(name.error("inaccessible parent method"));
        }
        self.expect("(")?;
        let args = self.arguments(scope, ")")?;
        let mut params = vec![Expr::Local(0)];
        params.extend(self.method_args(&method, args, name)?);
        Ok(Value::new(Expr::Call(method.id, params), method.result))
    }
}
