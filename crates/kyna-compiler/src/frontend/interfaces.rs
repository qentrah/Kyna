//! Resolve structural interface instances with their declared type arguments.
use super::lexer::Token;
use super::parser::Parser;
use super::{Diagnostic, Expr, Type};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Default, PartialEq)]
pub(super) struct Record {
    pub fields: BTreeMap<String, (Type, bool)>,
    pub methods: BTreeMap<String, usize>,
    pub calls: Vec<usize>,
    pub indexes: Vec<(Type, Type)>,
}
impl Record {
    fn inherit(&mut self, base: &Self, parent: Token<'_>) -> Result<(), Diagnostic> {
        for (name, field) in &base.fields {
            if self.methods.contains_key(name)
                || self
                    .fields
                    .get(name)
                    .is_some_and(|existing| existing != field)
            {
                return Err(
                    parent.coded("KSEM1506", format!("conflicting inherited field '{name}'"))
                );
            }
            self.fields.insert(name.clone(), *field);
        }
        for (name, signature) in &base.methods {
            if self.fields.contains_key(name)
                || self
                    .methods
                    .get(name)
                    .is_some_and(|existing| existing != signature)
            {
                return Err(
                    parent.coded("KSEM1506", format!("conflicting inherited method '{name}'"))
                );
            }
            self.methods.insert(name.clone(), *signature);
        }
        self.calls.extend_from_slice(&base.calls);
        self.indexes.extend_from_slice(&base.indexes);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Interfaces<'s> {
    offsets: HashMap<&'s str, usize>,
    instances: HashMap<(&'s str, Vec<Type>), usize>,
    pub records: Vec<Record>,
    pub substitutions: HashMap<&'s str, Type>,
    visiting: HashSet<&'s str>,
}
impl<'s> Interfaces<'s> {
    pub(super) fn name(&self, id: usize) -> Option<(&'s str, &[Type])> {
        self.instances
            .iter()
            .find_map(|((name, args), &index)| (index == id).then_some((*name, args.as_slice())))
    }

    pub fn index(tokens: &[Token<'s>]) -> Result<Self, Diagnostic> {
        let mut out = Self::default();
        for (index, pair) in tokens.windows(2).enumerate() {
            if pair[0].text == "intf" && out.offsets.insert(pair[1].text, index + 2).is_some() {
                return Err(pair[1].error("duplicate interface"));
            }
        }
        Ok(out)
    }
    pub fn contains(&self, name: &str) -> bool {
        self.offsets.contains_key(name)
    }
    pub fn literal(&mut self, record: Record) -> Type {
        if let Some(i) = self.records.iter().position(|r| r == &record) {
            return Type::Record(i);
        }
        let id = self.records.len();
        self.records.push(record);
        Type::Record(id)
    }
}
impl<'s> Parser<'s> {
    fn type_parameters(&mut self) -> Result<Vec<&'s str>, Diagnostic> {
        let mut params = vec![];
        if self.take("<") {
            loop {
                let p = self.identifier()?;
                if params.contains(&p.text) {
                    return Err(p.error("duplicate generic parameter"));
                }
                params.push(p.text);
                if self.take(">") {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(params)
    }
    pub(super) fn interface_declaration(&mut self) -> Result<(), Diagnostic> {
        let name = self.identifier()?;
        if self.classes.id(name.text).is_some() {
            return Err(name.error("duplicate type declaration"));
        }
        let params = self.type_parameters()?;
        self.instantiate_interface(name, vec![Type::Any; params.len()])?;
        while !matches!(self.peek().text, "{" | "") {
            self.cursor += 1;
        }
        self.skip_body()
    }
    pub(super) fn interface_ref(
        &mut self,
        name: Token<'s>,
        depth: usize,
    ) -> Result<usize, Diagnostic> {
        let mut args = vec![];
        if self.take("<") {
            loop {
                args.push(self.nested_type(depth + 1)?);
                if self.take(">") {
                    break;
                }
                self.expect(",")?;
            }
        }
        self.instantiate_interface(name, args)
    }
    pub(super) fn instantiate_interface(
        &mut self,
        name: Token<'s>,
        args: Vec<Type>,
    ) -> Result<usize, Diagnostic> {
        if let Some(&id) = self.interfaces.instances.get(&(name.text, args.clone())) {
            return Ok(id);
        }
        let offset = *self
            .interfaces
            .offsets
            .get(name.text)
            .ok_or_else(|| name.error("unknown interface"))?;
        if self.interfaces.visiting.len() >= 32 || !self.interfaces.visiting.insert(name.text) {
            return Err(name.coded("KSEM1501", "cyclic or excessively nested interface"));
        }
        let cursor = std::mem::replace(&mut self.cursor, offset);
        let params = self.type_parameters()?;
        if params.len() != args.len() {
            return Err(name.coded("KSEM1502", "incorrect number of interface type arguments"));
        }
        let subst = params.into_iter().zip(args.iter().copied()).collect();
        let old = std::mem::replace(&mut self.interfaces.substitutions, subst);
        let mut record = Record::default();
        if self.take("extends") {
            loop {
                let parent = self.identifier()?;
                if !self.interfaces.contains(parent.text) {
                    return Err(parent.coded(
                        "KSEM1506",
                        format!("unknown parent interface '{}'", parent.text),
                    ));
                }
                let id = self.interface_ref(parent, 0)?;
                record.inherit(&self.interfaces.records[id], parent)?;
                if !self.take(",") {
                    break;
                }
            }
        }
        self.expect("{")?;
        while !self.take("}") {
            if self.peek().text == "(" {
                let params = self.parameters()?.into_iter().map(|(_, t)| t).collect();
                self.expect(":")?;
                let ty = self.type_name()?;
                record.calls.push(self.contracts.signature(params, ty));
                self.expect(";")?;
                continue;
            }
            if self.take("[") {
                self.identifier()?;
                self.expect(":")?;
                let key = self.type_name()?;
                self.expect("]")?;
                self.expect(":")?;
                let value = self.type_name()?;
                record.indexes.push((key, value));
                self.expect(";")?;
                continue;
            }
            let method = self.take("fn") || self.take("func");
            let member = self.identifier()?;
            if record.fields.contains_key(member.text) || record.methods.contains_key(member.text) {
                return Err(member.coded(
                    "KSEM1102",
                    format!("duplicate interface member '{}'", member.text),
                ));
            }
            let optional = self.take("?");
            if method || self.peek().text == "(" {
                let params = self.parameters()?.into_iter().map(|(_, ty)| ty).collect();
                self.expect(":")?;
                let result = self.type_name()?;
                record.methods.insert(
                    member.text.to_owned(),
                    self.contracts.signature(params, result),
                );
            } else {
                self.expect(":")?;
                let ty = self.type_name()?;
                record.fields.insert(member.text.to_owned(), (ty, optional));
            }
            self.expect(";")?;
        }
        if let Some(&(key, element)) = record.indexes.first() {
            if key != Type::Text && key != Type::Any {
                return Err(name.coded("KSEM2403", "object index signatures require str keys"));
            }
            if record.indexes.iter().any(|pair| *pair != (key, element)) {
                return Err(name.coded("KSEM1506", "conflicting index signatures"));
            }
            record.indexes.truncate(1);
        }
        self.interfaces.substitutions = old;
        self.interfaces.visiting.remove(name.text);
        self.cursor = cursor;
        let id = self.interfaces.records.len();
        self.interfaces.records.push(record);
        self.interfaces.instances.insert((name.text, args), id);
        Ok(id)
    }
    pub(super) fn check_record(
        &self,
        actual: usize,
        expected: usize,
        mut expr: &Expr,
    ) -> Result<(), String> {
        while let Expr::At(_, inner) | Expr::BoxValue(inner) = expr {
            expr = inner;
        }
        // A fresh literal can adopt its destination's field types. An alias
        // retains a second writable view, so both must agree on each field.
        let fresh = matches!(expr, Expr::Object(_));
        let left = &self.interfaces.records[actual];
        let right = &self.interfaces.records[expected];
        if !right.calls.iter().all(|sig| left.calls.contains(sig)) {
            return Err("missing required call signature".into());
        }
        if let Some(&(_, element)) = right.indexes.first() {
            if left.indexes.first().is_some_and(|&(_, ty)| ty != element) {
                return Err("incompatible index signature".into());
            }
            for (name, &(ty, _)) in &left.fields {
                if !self.contracts.fits(ty, element) || (!fresh && ty != element) {
                    return Err(format!("field '{name}' expected {element}, found {ty}"));
                }
            }
            for (name, &sig) in &left.methods {
                if !self.contracts.fits(Type::Func(sig), element) {
                    return Err(format!("method '{name}' does not match index signature"));
                }
            }
        }
        for (name, sig) in &right.methods {
            if left.methods.get(name) != Some(sig) {
                return Err(format!("missing or incompatible method '{name}'"));
            }
        }
        for (name, (expected, optional)) in &right.fields {
            let Some((ty, maybe)) = left.fields.get(name) else {
                if *optional {
                    continue;
                }
                return Err(format!("missing required field '{name}'"));
            };
            if *maybe && !*optional {
                return Err(format!("required field '{name}' is optional"));
            }
            if let (Type::Record(a), Type::Record(b)) = (*ty, *expected) {
                if !fresh && self.interfaces.records[a] != self.interfaces.records[b] {
                    return Err(format!(
                        "field '{name}' has an incompatible writable record type"
                    ));
                }
                let nested = match expr {
                    Expr::Object(fields) => fields
                        .iter()
                        .find(|(key, _)| key == name)
                        .map(|(_, v)| v)
                        .unwrap_or(expr),
                    _ => expr,
                };
                self.check_record(a, b, nested)
                    .map_err(|reason| format!("in field '{name}', {reason}"))?;
            } else if !self.contracts.fits(*ty, *expected) || (!fresh && ty != expected) {
                return Err(format!("field '{name}' expected {expected}, found {ty}"));
            }
        }
        Ok(())
    }
}
