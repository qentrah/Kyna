//! Intern structural annotations so bindings carry a cheap type ID through checking.
use super::expressions::Value;
use super::intern::TypeTable;
use super::lexer::Token;
use super::parser::Parser;
use super::{Diagnostic, Expr, Type};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Contracts<'s> {
    pub signatures: TypeTable<(Vec<Type>, Type)>,
    pub elements: Vec<Type>,
    pub(super) unions: Vec<Vec<Type>>,
    pub aliases: HashMap<&'s str, Type>,
    alias_offsets: HashMap<&'s str, usize>,
    resolving: HashSet<&'s str>,
}

fn intern<T: PartialEq>(table: &mut Vec<T>, item: T) -> usize {
    if let Some(index) = table.iter().position(|entry| *entry == item) {
        return index;
    }
    let index = table.len();
    table.push(item);
    index
}

impl<'s> Contracts<'s> {
    pub fn index(tokens: &[Token<'s>]) -> Result<Self, Diagnostic> {
        let mut result = Self::default();
        for (offset, group) in tokens.windows(3).enumerate() {
            if group[0].text == "type"
                && group[2].text == "="
                && result
                    .alias_offsets
                    .insert(group[1].text, offset + 3)
                    .is_some()
            {
                return Err(group[1].error("duplicate type alias"));
            }
        }
        Ok(result)
    }
    pub fn signature(&mut self, params: Vec<Type>, result: Type) -> usize {
        self.signatures.intern((params, result))
    }
    pub fn merge(&mut self, mut types: Vec<Type>) -> Type {
        let Some(first) = types.first().copied() else {
            return Type::Void;
        };
        if types.iter().all(|&ty| ty == first) {
            return first;
        }
        if types.iter().all(|ty| ty.numeric()) {
            return Type::Num;
        }
        if types.contains(&Type::Any) {
            return Type::Any;
        }
        types.dedup();
        Type::Union(intern(&mut self.unions, types))
    }
    pub(super) fn nullable(&mut self, ty: Type) -> Type {
        match ty {
            Type::Any | Type::Null | Type::Optional(_) => ty,
            Type::Union(id) if self.unions[id].contains(&Type::Null) => ty,
            _ => ty
                .scalar()
                .map(Type::Optional)
                .unwrap_or_else(|| self.merge(vec![ty, Type::Null])),
        }
    }

    pub fn list(&mut self, ty: Type) -> Type {
        Type::List(intern(&mut self.elements, ty))
    }
    pub(super) fn fits(&self, actual: Type, expected: Type) -> bool {
        if actual == expected || expected == Type::Any || actual == Type::Any {
            return true;
        }
        match (actual, expected) {
            (Type::Union(id), _) => self.unions[id].iter().all(|t| self.fits(*t, expected)),
            (_, Type::Union(id)) => self.unions[id].iter().any(|t| self.fits(actual, *t)),
            (_, Type::Num) => actual.numeric(),
            (Type::List(_), Type::Array) => true,
            (Type::Func(_), Type::Func(usize::MAX)) => true,
            (_, Type::Optional(inner)) => inner.accepts(actual),
            _ => false,
        }
    }
    pub fn coerce(&self, value: Value, expected: Type, at: Token<'s>) -> Result<Expr, Diagnostic> {
        if expected == value.ty {
            return Ok(value.expr);
        }
        match expected {
            Type::Union(_) if self.fits(value.ty, expected) => return Ok(value.boxed()),
            Type::Func(usize::MAX) if matches!(value.ty, Type::Func(_)) => return Ok(value.expr),
            Type::List(_) if matches!(&value.expr,Expr::Array(items) if items.is_empty()) => {
                return Ok(value.expr)
            }
            _ => {}
        }
        value.require(expected, at)
    }
}

impl<'s> Parser<'s> {
    pub(super) fn type_name(&mut self) -> Result<Type, Diagnostic> {
        self.nested_type(0)
    }
    pub(super) fn type_alias(&mut self) -> Result<(), Diagnostic> {
        let name = self.identifier()?;
        self.expect("=")?;
        let ty = self.nested_type(0)?;
        self.expect(";")?;
        self.contracts.aliases.insert(name.text, ty);
        Ok(())
    }

    pub(super) fn nested_type(&mut self, depth: usize) -> Result<Type, Diagnostic> {
        let token = self.peek();
        if depth >= 32 {
            return Err(token.error("type nesting exceeds 32 levels"));
        }
        let mut ty = match token.text {
            "fn" | "func" => {
                self.cursor += 1;
                if token.text == "func" && self.peek().text != "(" {
                    Type::Func(usize::MAX)
                } else {
                    self.expect("(")?;
                    let mut params = Vec::new();
                    if !self.take(")") {
                        loop {
                            params.push(self.nested_type(depth + 1)?);
                            if self.take(")") {
                                break;
                            }
                            self.expect(",")?;
                        }
                    }
                    self.expect(":")?;
                    let result = self.nested_type(depth + 1)?;
                    Type::Func(self.contracts.signature(params, result))
                }
            }
            word => {
                self.cursor += 1;
                match word {
                    "int" => Type::Int,
                    "float" => Type::Float,
                    "num" => Type::Num,
                    "char" => Type::Char,
                    "bool" => Type::Bool,
                    "str" | "string" => Type::Text,
                    "void" => Type::Void,
                    "null" => Type::Null,
                    "any" => Type::Any,
                    "object" => Type::Object,
                    "array" if self.take("<") => {
                        let element = self.nested_type(depth + 1)?;
                        if !self.take_type_close() {
                            return Err(self.peek().error("expected '>'"));
                        }
                        self.contracts.list(element)
                    }
                    "array" => Type::Array,
                    _ if self.classes.id(word).is_some() => {
                        Type::Class(self.classes.id(word).unwrap())
                    }
                    _ if self.interfaces.substitutions.contains_key(word) => {
                        self.interfaces.substitutions[word]
                    }
                    _ if self.interfaces.contains(word) => {
                        Type::Record(self.interface_ref(token, depth)?)
                    }
                    _ if self.contracts.aliases.contains_key(word) => self.contracts.aliases[word],
                    _ if self.contracts.alias_offsets.contains_key(word) => {
                        if !self.contracts.resolving.insert(word) {
                            return Err(token.coded("KSEM1501", "cyclic type alias"));
                        }
                        let saved = self.cursor;
                        self.cursor = self.contracts.alias_offsets[word];
                        let resolved = self.nested_type(depth + 1)?;
                        self.cursor = saved;
                        self.contracts.resolving.remove(word);
                        self.contracts.aliases.insert(word, resolved);
                        resolved
                    }
                    _ => return Err(token.error(format!("unknown type '{word}'"))),
                }
            }
        };
        if self.take("?") {
            ty = if let Some(s) = ty.scalar() {
                Type::Optional(s)
            } else {
                Type::Union(intern(&mut self.contracts.unions, vec![ty, Type::Null]))
            };
        }
        if self.take("|") {
            let other = self.nested_type(depth + 1)?;
            if ty != other {
                ty = Type::Union(intern(&mut self.contracts.unions, vec![ty, other]));
            }
        }
        Ok(ty)
    }
}
