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
    pub(super) parameters: HashMap<usize, (&'s str, Type)>,
    pub signatures: Vec<Signature>,
    signature_ids: HashMap<Signature, usize>,
    pub elements: Vec<Type>,
    pub(super) unions: Vec<Vec<Type>>,
    pub generic_aliases: HashMap<&'s str, (Vec<usize>, Type)>,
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
    pub(super) fn union(&mut self, mut arms: Vec<Type>) -> Type {
        arms.dedup();
        if arms.len() == 1 {
            return arms[0];
        }
        if arms.len() == 2 && arms.contains(&Type::Null) {
            if let Some(s) = arms.iter().find_map(|t| t.scalar()) {
                return Type::Optional(s);
            }
        }
        Type::Union(intern(&mut self.unions, arms))
    }
    pub fn future(&mut self, result: Type) -> Type {
        Type::Future(intern(&mut self.elements, result))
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
            (Type::Narrow(_), Type::Int) | (Type::F32, Type::Float) => true,
            (Type::Narrow(width), Type::U64) => !width.signed,
            (Type::Narrow(a), Type::Narrow(b)) => b.contains(a),
            (_, Type::Num) => actual.numeric(),
            (Type::List(_), Type::Array) => true,
            (Type::Func(_), Type::Func(usize::MAX)) => true,
            (_, Type::Optional(inner)) => inner.accepts(actual),
            _ => false,
        }
    }
    // Resolve the interned graph once. Shared aliases can repeat a subtree
    // exponentially, so visit each type at most once.
    pub(super) fn runtime_arms(&self, ty: Type, at: Token<'s>) -> Result<Vec<String>, Diagnostic> {
        let mut pending = vec![ty];
        let mut seen = HashSet::new();
        let mut arms = Vec::new();
        while let Some(arm) = pending.pop() {
            if !seen.insert(arm) {
                continue;
            }
            match arm {
                Type::Union(id) => pending.extend(self.unions[id].iter().rev().copied()),
                Type::Optional(_) => {
                    arms.push(arm.to_string().trim_end_matches('?').to_owned());
                    pending.push(Type::Null);
                }
                // Runtime tags alone cannot establish a structural contract.
                Type::Enum(_)
                | Type::Future(_)
                | Type::Parameter(_)
                | Type::Record(_)
                | Type::Class(_)
                | Type::List(_)
                | Type::Void => {
                    return Err(at.coded(
                        "KSEM1505",
                        "cannot verify a dynamic value against this union",
                    ))
                }
                Type::Func(id) if id != usize::MAX => {
                    return Err(at.coded("KSEM1505", "cannot verify a dynamic function signature"))
                }
                _ => arms.push(arm.to_string()),
            }
        }
        Ok(arms)
    }
    pub fn coerce(&self, value: Value, expected: Type, at: Token<'s>) -> Result<Expr, Diagnostic> {
        if expected == value.ty {
            return Ok(value.expr);
        }
        match expected {
            Type::Enum(_) => return Err(at.coded("KSEM1505", "expected the same enum type")),
            Type::Future(_) => {
                return Err(at.coded("KSEM1505", "expected a future with the same result type"))
            }
            Type::Parameter(_) => {
                return Err(at.coded("KSEM1505", "expected the same generic type parameter"))
            }
            Type::Union(_) if value.ty == Type::Any => {
                return Ok(Expr::CheckUnion(
                    self.runtime_arms(expected, at)?,
                    Box::new(value.expr),
                ));
            }
            Type::Union(_) if self.fits(value.ty, expected) => return Ok(value.boxed()),
            Type::Func(usize::MAX) if matches!(value.ty, Type::Func(_)) => return Ok(value.expr),
            Type::List(id)
                if matches!(self.elements[id], Type::Narrow(_) | Type::F32 | Type::U64)
                    && matches!(value.expr, Expr::Array(_)) =>
            {
                let Expr::Array(items) = value.expr else {
                    unreachable!()
                };
                let dest = self.elements[id];
                let mut converted = Vec::with_capacity(items.len());
                for item in items {
                    let source = match value.ty {
                        Type::List(i) => self.elements[i],
                        _ => match &item {
                            Expr::BoxValue(inner) if matches!(**inner, Expr::Int(_)) => Type::Int,
                            Expr::Uint(_) => Type::U64,
                            _ => {
                                return Err(
                                    at.coded("KSEM1505", "expected homogeneous numeric elements")
                                )
                            }
                        },
                    };
                    let expr = match item {
                        Expr::BoxValue(inner) => *inner,
                        e => e,
                    };
                    let coerced = Value::new(expr, source).require(dest, at)?;
                    converted.push(Value::new(coerced, dest).boxed());
                }
                return Ok(Expr::Array(converted));
            }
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
        if self.classes.id(name.text).is_some()
            || self.interfaces.contains(name.text)
            || self.enums.names.contains_key(name.text)
        {
            return Err(name.coded(
                "KSEM1102",
                format!("duplicate type declaration '{}'", name.text),
            ));
        }
        if self.peek().text == "<" {
            if self.contracts.generic_aliases.contains_key(name.text)
                || self.contracts.alias_offsets.contains_key(name.text)
            {
                return Err(name.coded("KSEM1102", "duplicate type alias"));
            }
            let params = self.generic_parameters()?;
            self.expect("=")?;
            let ty = self.nested_type(0)?;
            self.expect(";")?;
            self.interfaces.substitutions.clear();
            self.contracts
                .generic_aliases
                .insert(name.text, (params, ty));
            return Ok(());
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
                    "int" | "i64" => Type::Int,
                    "f64" => Type::Float,
                    "u64" => Type::U64,
                    "f32" => Type::F32,
                    "bytes" => Type::Bytes,
                    w if super::scope::Width::parse(w).is_some() => {
                        Type::Narrow(super::scope::Width::parse(w).unwrap())
                    }
                    "float" => Type::Float,
                    "num" => Type::Num,
                    "char" => Type::Char,
                    "bool" => Type::Bool,
                    "str" | "string" => Type::Text,
                    "void" => Type::Void,
                    "null" => Type::Null,
                    "any" => Type::Any,
                    "object" => Type::Object,
                    "Future" if self.take("<") => {
                        let result = self.nested_type(depth + 1)?;
                        self.expect(">")?;
                        self.contracts.future(result)
                    }
                    "array" if self.take("<") => {
                        let element = self.nested_type(depth + 1)?;
                        self.expect(">")?;
                        self.contracts.list(element)
                    }
                    "array" => Type::Array,
                    _ if self.enums.names.contains_key(word) => Type::Enum(self.enums.names[word]),
                    _ if self.classes.id(word).is_some() => {
                        Type::Class(self.class_reference(token, depth)?)
                    }
                    _ if self.interfaces.substitutions.contains_key(word) => {
                        self.interfaces.substitutions[word]
                    }
                    _ if self.interfaces.contains(word) => {
                        Type::Record(self.interface_ref(token, depth)?)
                    }
                    _ if self.contracts.generic_aliases.contains_key(word) => {
                        let (params, body) = self.contracts.generic_aliases[word].clone();
                        self.expect("<")?;
                        let mut bindings = HashMap::new();
                        for (i, param) in params.into_iter().enumerate() {
                            if i > 0 {
                                self.expect(",")?;
                            }
                            let arg = self.nested_type(depth + 1)?;
                            self.infer(Type::Parameter(param), arg, &mut bindings, token)?;
                        }
                        self.expect(">")?;
                        self.substitute(body, &bindings, token)?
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
                ty = match (ty, other) {
                    (Type::Null, t) | (t, Type::Null) if t.scalar().is_some() => {
                        Type::Optional(t.scalar().unwrap())
                    }
                    _ => Type::Union(intern(&mut self.contracts.unions, vec![ty, other])),
                };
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
