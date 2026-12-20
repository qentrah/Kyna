//! Nominal class declarations, constructor lowering, and virtual/super method calls.
use super::expressions::Value;
use super::flow::can_fall_through;
use super::lexer::Token;
use super::parser::Parser;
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
    global: Option<usize>,
    owner: usize,
    ty: Type,
    initialized: bool,
    access: Access,
}

impl Field {
    fn value(&self, expr: Expr) -> Value {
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
            .find_map(|(&n, &i)| (i == id).then_some(n))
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
                    && m.params.iter().map(|(_, t)| t).eq(params)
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
            let mut first_visibility: Option<Token<'s>> = None;
            let mut overriding = false;
            let mut abstract_method = false;
            let mut final_method = false;
            let mut static_method = false;
            let mut method_only_modifier = None;
            loop {
                let modifier = self.peek();
                match modifier.text {
                    "public" | "private" | "protected" => {
                        if let Some(first) = first_visibility {
                            let kind = if modifier.text == first.text {
                                "duplicate"
                            } else {
                                "conflicting"
                            };
                            let first_line = match modifier.line - first.line {
                                0 => String::new(),
                                1 => ", one line above".into(),
                                lines => format!(", {lines} lines above"),
                            };
                            return Err(modifier.error(format!(
                                "{kind} visibility modifier `{}` (first modifier `{}` at column {}{first_line})",
                                modifier.text, first.text, first.column
                            )));
                        }
                        first_visibility = Some(modifier);
                        access = match modifier.text {
                            "public" => Access::Public,
                            "private" => Access::Private,
                            _ => Access::Protected,
                        };
                    }
                    "override" => {
                        overriding = true;
                        method_only_modifier.get_or_insert(modifier);
                    }
                    "abstract" => {
                        abstract_method = true;
                        method_only_modifier.get_or_insert(modifier);
                    }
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
                let annotated = self.peek().text != "=";
                if annotated {
                    self.expect(":")?;
                }
                if let Some(modifier) = method_only_modifier {
                    return Err(modifier.error(format!(
                        "`{}` cannot be applied to a class field",
                        modifier.text
                    )));
                }
                let annotation = annotated.then(|| self.type_name()).transpose()?;
                let initialized = self.take_initializer();
                let (ty, initial) = if initialized {
                    let at = self.peek();
                    let value = self.statement_expression(&mut Scope::default())?;
                    if let Some(ty) = annotation {
                        (ty, Value::new(self.coerce(value, ty, field)?, ty).boxed())
                    } else if matches!(value.ty, Type::Null | Type::Any | Type::Void) {
                        return Err(at.coded(
                            "KSEM1508",
                            format!(
                                "field initializer of type {} requires a type annotation",
                                value.ty
                            ),
                        ));
                    } else {
                        (value.ty, value.boxed())
                    }
                } else {
                    (
                        annotation.expect("field without initializer has an annotation"),
                        Value::new(Expr::Null, Type::Null).boxed(),
                    )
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
                                initialized,
                                access,
                                initial,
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
                self.declare_type(*param, *ty, "parameter");
                locals.bind(*param, *ty, false)?;
            }
            let body = self.block(&mut locals, true, 0)?;
            if method.result != Type::Void && can_fall_through(&body) {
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
}

mod members;
