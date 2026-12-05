//! Resolve structural interface instances with their declared type arguments.
use super::lexer::Token;
use super::parser::Parser;
use super::{Diagnostic, Type};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Default, PartialEq)]
pub(super) struct Record {
    pub fields: BTreeMap<String, (Type, bool)>,
    pub methods: BTreeMap<String, usize>,
    pub calls: Vec<usize>,
    pub indexes: Vec<(Type, Type)>,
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
    pub fn name(&self, id: usize) -> Option<(&str, &[Type])> {
        self.instances.iter().find_map(|((name, args), &instance)| {
            (instance == id).then_some((*name, args.as_slice()))
        })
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
    fn instantiate_interface(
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
                if self.interfaces.contains(parent.text) {
                    let id = self.interface_ref(parent, 0)?;
                    let base = &self.interfaces.records[id];
                    record.fields.extend(base.fields.clone());
                    record.methods.extend(base.methods.clone());
                    record.calls.extend_from_slice(&base.calls);
                    record.indexes.extend_from_slice(&base.indexes);
                } else if self.take("<") {
                    loop {
                        self.type_name()?;
                        if self.take(">") {
                            break;
                        }
                        self.expect(",")?;
                    }
                }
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
        self.interfaces.substitutions = old;
        self.interfaces.visiting.remove(name.text);
        self.cursor = cursor;
        let id = self.interfaces.records.len();
        self.interfaces.records.push(record);
        self.interfaces.instances.insert((name.text, args), id);
        Ok(id)
    }
    pub(super) fn record_fits(&self, actual: usize, expected: usize) -> bool {
        let left = &self.interfaces.records[actual];
        let right = &self.interfaces.records[expected];
        right.calls.iter().all(|sig| left.calls.contains(sig))
            && right
                .methods
                .iter()
                .all(|(k, v)| left.methods.get(k) == Some(v))
            && right.fields.iter().all(|(k, (expected, optional))| {
                left.fields.get(k).map_or(*optional, |(ty, maybe)| {
                    (!*maybe || *optional)
                        && match (*ty, *expected) {
                            (Type::Record(a), Type::Record(b)) => self.record_fits(a, b),
                            _ => self.contracts.fits(*ty, *expected),
                        }
                })
            })
    }
}
