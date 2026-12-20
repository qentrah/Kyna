//! Nominal class declarations, constructor lowering, and virtual/super method calls.
use super::expressions::Value;
use super::lexer::Token;
use super::parser::{always_returns, Parser};
use super::scope::Scope;
use super::{Diagnostic, Expr, Function, Stmt, Type};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    abstract_method: bool,
    final_method: bool,
    static_method: bool,
}

#[derive(Clone)]
struct Field {
    initial: Expr,
    initialized: bool,
    global: Option<usize>,
    owner: usize,
    ty: Type,
    access: Access,
}

impl Field {
    fn read(&self, expr: Expr) -> Value {
        if self.initialized || matches!(self.ty, Type::Parameter(_)) {
            return Value::field(expr, self.ty);
        }
        // Uninitialized fields preserve their runtime null until assigned.
        let mut value = Value::new(expr, Type::Any);
        value.field_type = Some(self.ty);
        value
    }
}

#[derive(Clone, Default)]
struct Class<'s> {
    parent: Option<usize>,
    fields: BTreeMap<&'s str, Field>,
    methods: BTreeMap<&'s str, Method<'s>>,
    defined: bool,
    final_class: bool,
    abstract_class: bool,
    field_order: Vec<&'s str>,
}

#[derive(Default)]
pub(super) struct Classes<'s> {
    names: HashMap<&'s str, usize>,
    classes: Vec<Class<'s>>,
    templates: HashMap<usize, Vec<usize>>,
    specialization_depth: usize,
    instances: HashMap<(usize, Vec<Type>), usize>,
}

impl<'s> Classes<'s> {
    pub fn collect(tokens: &[Token<'s>]) -> Result<Self, Diagnostic> {
        let mut declarations = Self::default();
        for (offset, pair) in tokens.windows(2).enumerate() {
            if pair[0].text == "class" {
                let id = declarations.classes.len();
                if declarations.names.insert(pair[1].text, id).is_some() {
                    return Err(pair[1].error("duplicate class declaration"));
                }
                if tokens.get(offset + 2).is_some_and(|t| t.text == "<") {
                    declarations.templates.insert(id, Vec::new());
                }
                declarations.classes.push(Class::default());
            }
        }
        Ok(declarations)
    }
    pub(super) fn arguments(&self, id: usize) -> Option<&[Type]> {
        self.instances
            .iter()
            .find_map(|((_, args), &i)| (i == id).then_some(args.as_slice()))
    }
    pub(super) fn name(&self, id: usize) -> &'s str {
        let id = self
            .instances
            .iter()
            .find_map(|((base, _), &i)| (i == id).then_some(*base))
            .unwrap_or(id);
        self.names
            .iter()
            .find_map(|(&name, &index)| (index == id).then_some(name))
            .unwrap_or("class")
    }

    pub fn id(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }
    pub fn conforms(
        &self,
        id: usize,
        record: &super::interfaces::Record,
        contracts: &super::contracts::Contracts<'s>,
    ) -> bool {
        self.classes[id].conforms(record, contracts)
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

impl Class<'_> {
    fn conforms(
        &self,
        record: &super::interfaces::Record,
        contracts: &super::contracts::Contracts<'_>,
    ) -> bool {
        // Instances expose named members only. Treating one as an indexed
        // record would bypass access checks on its private fields.
        if !record.calls.is_empty() || !record.indexes.is_empty() {
            return false;
        }
        record.fields.iter().all(|(name, (ty, optional))| {
            self.fields.get(name.as_str()).map_or(*optional, |f| {
                f.access == Access::Public && f.global.is_none() && f.ty == *ty
            })
        }) && record.methods.iter().all(|(name, id)| {
            self.methods.get(name.as_str()).is_some_and(|m| {
                let (params, result) = &contracts.signatures[*id];
                m.access == Access::Public
                    && !m.static_method
                    && contracts.fits(m.result, *result)
                    && m.params.iter().map(|(_, t)| t).eq(params.iter())
            })
        })
    }
}

impl<'s> Parser<'s> {
    // Generic methods share one boxed implementation. Each instantiation
    // has its own nominal identity and substituted public member signatures.
    fn specialize_class(
        &mut self,
        base: usize,
        args: &[Type],
        id: usize,
        at: Token<'s>,
    ) -> Result<(), Diagnostic> {
        let params = &self.classes.templates[&base];
        if params.len() != args.len() {
            return Err(at.coded("KSEM1502", "incorrect number of class type arguments"));
        }
        let mut bindings = HashMap::new();
        for (&param, &ty) in params.iter().zip(args) {
            let (_, bound) = self.contracts.parameters[&param];
            if ty == Type::Void
                || bound != Type::Any && (ty == Type::Any || !self.contracts.fits(ty, bound))
            {
                return Err(at.coded("KSEM1505", "class type argument violates its constraint"));
            }
            bindings.insert(param, ty);
        }
        let mut class = self.classes.classes[base].clone();
        for field in class.fields.values_mut() {
            field.ty = self.substitute(field.ty, &bindings, at)?;
        }
        for method in class.methods.values_mut() {
            for (_, ty) in &mut method.params {
                *ty = self.substitute(*ty, &bindings, at)?;
            }
            method.result = self.substitute(method.result, &bindings, at)?;
        }
        self.classes.classes[id] = class;
        Ok(())
    }

    pub(super) fn class_reference(
        &mut self,
        name: Token<'s>,
        depth: usize,
    ) -> Result<usize, Diagnostic> {
        let base = self
            .classes
            .id(name.text)
            .ok_or_else(|| name.error("unknown class"))?;
        if !self.classes.templates.contains_key(&base) {
            return Ok(base);
        }
        self.expect("<")?;
        let mut args = Vec::new();
        loop {
            args.push(self.nested_type(depth + 1)?);
            if self.take(">") {
                break;
            }
            self.expect(",")?;
        }
        self.class_instance(base, args, name)
    }
    pub(super) fn class_instance(
        &mut self,
        base: usize,
        args: Vec<Type>,
        name: Token<'s>,
    ) -> Result<usize, Diagnostic> {
        let key = (base, args);
        if let Some(&id) = self.classes.instances.get(&key) {
            return Ok(id);
        }
        let id = self.classes.classes.len();
        self.classes.classes.push(Class::default());
        self.classes.instances.insert(key.clone(), id);
        if self.classes.classes[base].defined {
            if self.classes.specialization_depth >= 24 {
                return Err(name.coded("KSEM1501", "generic class expansion exceeds 24 levels"));
            }
            self.classes.specialization_depth += 1;
            let result = self.specialize_class(base, &key.1, id, name);
            self.classes.specialization_depth -= 1;
            result?;
        }
        Ok(id)
    }

    pub(super) fn class_declaration(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        let mut static_initializers = Vec::new();
        let mut final_class = false;
        let mut abstract_class = false;
        while matches!(self.peek().text, "final" | "abstract") {
            let at = self.peek();
            let flag = if at.text == "final" {
                &mut final_class
            } else {
                &mut abstract_class
            };
            if *flag {
                return Err(at.error("duplicate class modifier"));
            }
            self.cursor += 1;
            *flag = true;
        }
        if final_class && abstract_class {
            return Err(self.peek().error("class cannot be both abstract and final"));
        }
        self.expect("class")?;
        let name = self.identifier()?;
        let id = self.classes.id(name.text).expect("class was indexed");
        let generic = self.classes.templates.contains_key(&id);
        if generic {
            let params = self.generic_parameters()?;
            self.classes.templates.insert(id, params);
        }
        let mut class = if self.take("extends") {
            let parent = self.identifier()?;
            let base = self
                .classes
                .id(parent.text)
                .ok_or_else(|| parent.error("unknown parent class"))?;
            if self.classes.templates.contains_key(&base) {
                return Err(parent.error("generic base classes are not supported"));
            }
            if !self.classes.classes[base].defined {
                return Err(parent.error("parent class must be defined before its subclass"));
            }
            let mut class = self.classes.classes[base].clone();
            if class.final_class {
                return Err(parent.error("cannot extend a final class"));
            }
            class.parent = Some(base);
            class
        } else {
            Class::default()
        };
        class.final_class = final_class;
        class.abstract_class = abstract_class;
        let mut contracts = Vec::new();
        if self.take("implements") {
            loop {
                let contract = self.identifier()?;
                contracts.push((contract, self.interface_ref(contract, 0)?));
                if !self.take(",") {
                    break;
                }
            }
        }
        self.expect("{")?;
        while !self.take("}") {
            let mut access = Access::Private;
            let mut overriding = false;
            let mut abstract_method = false;
            let mut final_method = false;
            let mut static_method = false;
            loop {
                match self.peek().text {
                    "public" => access = Access::Public,
                    "private" => access = Access::Private,
                    "protected" => access = Access::Protected,
                    "override" => overriding = true,
                    "abstract" => abstract_method = true,
                    "final" => final_method = true,
                    "static" => static_method = true,
                    _ => break,
                }
                self.cursor += 1;
            }
            if generic && static_method {
                return Err(self
                    .peek()
                    .error("generic classes require instance members"));
            }
            let is_method = self.take("fn") || self.take("func");
            if is_method || self.peek().text == "init" {
                let method_name = if is_method {
                    self.identifier()?
                } else {
                    let token = self.peek();
                    self.cursor += 1;
                    token
                };
                let params = self.parameters()?;
                let result = if self.take(":") {
                    self.type_name()?
                } else if abstract_method {
                    Type::Void
                } else {
                    self.inferred_result()?
                };
                if abstract_method
                    && (!abstract_class
                        || static_method
                        || final_method
                        || method_name.text == "init")
                {
                    return Err(method_name.error("invalid abstract method declaration"));
                }
                if method_name.text == "init" && static_method {
                    return Err(method_name.error("constructor cannot be static"));
                }
                if method_name.text == "init" && result != Type::Void {
                    return Err(method_name.error("constructor must return void"));
                }
                if class.fields.contains_key(method_name.text) {
                    return Err(method_name.error("method conflicts with field"));
                }
                if let Some(previous) = class.methods.get(method_name.text) {
                    if previous.final_method
                        || previous.static_method != static_method
                        || access < previous.access
                    {
                        return Err(
                            method_name.error("override conflicts with inherited method modifiers")
                        );
                    }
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
                let body_start = self.cursor;
                if abstract_method {
                    self.expect(";")?;
                } else {
                    self.extra.push(None);
                    self.skip_body()?;
                }
                class.methods.insert(
                    method_name.text,
                    Method {
                        owner: id,
                        id: fid,
                        params,
                        result,
                        access,
                        body_start,
                        abstract_method,
                        final_method,
                        static_method,
                    },
                );
            } else {
                let field = self.identifier()?;
                self.expect(":")?;
                let ty = self.type_name()?;
                let initialized = self.take("=");
                let initial = if initialized {
                    let value = self.statement_expression(&mut Scope::default())?;
                    Value::new(self.coerce(value, ty, field)?, ty).boxed()
                } else {
                    Value::new(Expr::Null, Type::Null).boxed()
                };
                self.expect(";")?;
                let global = if static_method {
                    let slot = self.globals.reserve();
                    static_initializers.push(Stmt::DefineGlobal(slot, initial.clone()));
                    Some(slot)
                } else {
                    class.field_order.push(field.text);
                    None
                };
                if class.methods.contains_key(field.text)
                    || class
                        .fields
                        .insert(
                            field.text,
                            Field {
                                owner: id,
                                ty,
                                access,
                                initial,
                                initialized,
                                global,
                            },
                        )
                        .is_some()
                {
                    return Err(field.error("duplicate class member"));
                }
            }
        }
        if !abstract_class && class.methods.values().any(|m| m.abstract_method) {
            return Err(name.error("concrete class must implement all abstract methods"));
        }
        for (name, contract) in contracts {
            if !class.conforms(&self.interfaces.records[contract], &self.contracts) {
                return Err(name.coded("KSEM1506", "class does not implement interface contract"));
            }
        }
        let end = self.cursor;
        class.defined = true;
        self.classes.classes[id] = class.clone();
        if generic {
            let pending: Vec<_> = self
                .classes
                .instances
                .iter()
                .filter(|((base, _), _)| *base == id)
                .map(|((_, args), &instance)| (args.clone(), instance))
                .collect();
            for (args, instance) in pending {
                self.specialize_class(id, &args, instance, name)?;
            }
        }
        self.owner = Some(id);
        for method in class
            .methods
            .values()
            .filter(|m| m.owner == id && !m.abstract_method)
        {
            self.cursor = method.body_start;
            self.result = Some(method.result);
            let main_cells = std::mem::take(&mut self.cells);
            let mut locals = Scope::default();
            if !method.static_method {
                locals.bind(
                    Token {
                        text: "self",
                        ..name
                    },
                    Type::Class(id),
                    false,
                )?;
            }
            for (param, ty) in &method.params {
                locals.bind(*param, *ty, false)?;
                self.declare_type(*param, *ty, "parameter");
            }
            let body = self.block(&mut locals, true, 0)?;
            if method.result != Type::Void && !always_returns(&body) {
                return Err(name.error("method requires a return value on every path"));
            }
            let params = (!method.static_method)
                .then_some(Type::Class(id))
                .into_iter()
                .chain(method.params.iter().map(|(_, ty)| *ty))
                .collect();
            self.extra[method.id - self.top_function_count] = Some(Function {
                name: class
                    .methods
                    .iter()
                    .find(|(_, m)| m.id == method.id)
                    .map(|(field, _)| format!("{}.{}", name.text, field))
                    .unwrap_or_else(|| name.text.into()),
                cells: std::mem::replace(&mut self.cells, main_cells),
                params,
                result: method.result,
                body,
            });
        }
        self.result = None;
        self.owner = None;
        self.interfaces.substitutions.clear();
        self.cursor = end;
        Ok(static_initializers)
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
            .map(|(v, (_, ty))| self.coerce_argument(v, *ty))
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
            if field.global.is_some() {
                return Err(name.error("static field requires class receiver"));
            }
            if !self.can_access(field.owner, field.access) {
                return Err(name.error("inaccessible field"));
            }
            return Ok(field.read(member));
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

    pub(super) fn static_member(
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
            return Ok(f.read(Expr::Global(id)));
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
