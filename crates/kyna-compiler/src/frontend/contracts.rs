//! Intern structural annotations so bindings carry a cheap type ID through checking.
use super::expressions::Value;
use super::lexer::Token;
use super::parser::Parser;
use super::{Diagnostic, Expr, Type};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Signature = (Rc<[Type]>, Type);

#[derive(Default)]
pub(super) struct Contracts<'s> {
    pub signatures: Vec<Signature>,
    signature_ids: HashMap<Signature, usize>,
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
        // Most small programs reuse a handful of signatures. Compare the borrowed
        // parameters directly before allocating a shared slice or hashing a key.
        if self.signatures.len() <= 8 {
            if let Some(id) = self
                .signatures
                .iter()
                .position(|(args, ret)| *ret == result && args.as_ref() == params.as_slice())
            {
                return id;
            }
        }
        // Keep source-order IDs and share the immutable parameters with the lookup key.
        let signature: Signature = (params.into(), result);
        *self
            .signature_ids
            .entry(signature.clone())
            .or_insert_with(|| {
                let id = self.signatures.len();
                self.signatures.push(signature);
                id
            })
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
        if self.classes.id(name.text).is_some() || self.interfaces.contains(name.text) {
            return Err(name.coded(
                "KSEM1102",
                format!("duplicate type declaration '{}'", name.text),
            ));
        }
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
                        self.expect(">")?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_signatures_keep_first_ids_across_nested_uses() {
        let mut contracts = Contracts::default();
        let first = contracts.signature(vec![Type::Int, Type::Text], Type::Int);
        assert_eq!(first, 0);
        assert_eq!(
            contracts.signature(vec![Type::Text, Type::Int], Type::Int),
            1
        );
        assert_eq!(
            contracts.signature(vec![Type::Int, Type::Text], Type::Bool),
            2
        );
        let nested = contracts.signature(vec![Type::Func(first)], Type::Text);
        assert_eq!(nested, 3);
        let repeated = contracts.signature(vec![Type::Int, Type::Text], Type::Int);
        assert_eq!(repeated, first);
        assert_eq!(
            contracts.signature(vec![Type::Func(repeated)], Type::Text),
            nested
        );
        assert_eq!(contracts.signatures.len(), 4);
        // Cross the small-table threshold and resolve both earlier and later IDs.
        for arity in 0..16 {
            assert_eq!(
                contracts.signature(vec![Type::Int; arity], Type::Void),
                4 + arity
            );
        }
        assert_eq!(
            contracts.signature(vec![Type::Int, Type::Text], Type::Int),
            first
        );
        assert_eq!(contracts.signature(vec![Type::Int; 15], Type::Void), 19);
        assert_eq!(contracts.signatures.len(), 20);
    }

    #[test]
    fn mismatched_callback_reports_the_argument_span() {
        let source = "fn apply(cb: fn(int): int): int { return cb(1); }
fn wrong(n: str): int { return 1; }
print(apply(wrong));";
        let error = crate::check_detailed(source).unwrap_err();
        assert_eq!(error.code, "KSEM1202");
        assert_eq!(error.start..error.end, 98..103);
        assert_eq!(&source[error.start..error.end], "wrong");
    }
}
