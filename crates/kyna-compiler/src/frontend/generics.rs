//! Infer a substitution from call arguments, then check the complete instantiated
//! signature. Keep parameter identities scoped to their original source spans.
use super::{lexer::Token, parser::Parser, Diagnostic, Type};
use std::collections::{HashMap, HashSet};

impl<'s> Parser<'s> {
    fn components(&self, ty: Type) -> Vec<Type> {
        match ty {
            Type::List(id) | Type::Future(id) => vec![self.contracts.elements[id]],
            Type::Union(id) => self.contracts.unions[id].clone(),
            Type::Func(id) if id != usize::MAX => {
                let (params, ret) = &self.contracts.signatures[id];
                params.iter().copied().chain([*ret]).collect()
            }
            Type::Class(id) => self.classes.arguments(id).unwrap_or_default().to_vec(),
            Type::Record(id) => self
                .interfaces
                .name(id)
                .map_or_else(Vec::new, |(_, args)| args.to_vec()),
            _ => vec![],
        }
    }
    pub(super) fn contains_parameter(&self, ty: Type, param: Type) -> bool {
        let mut seen = HashSet::new();
        let mut todo = vec![ty];
        while let Some(t) = todo.pop() {
            if t == param {
                return true;
            }
            if seen.insert(t) {
                todo.extend(self.components(t));
            }
        }
        false
    }

    pub(super) fn infer(
        &self,
        formal: Type,
        actual: Type,
        bindings: &mut HashMap<usize, Type>,
        at: Token<'s>,
    ) -> Result<(), Diagnostic> {
        let mut seen = HashSet::new();
        let mut todo = vec![(formal, actual)];
        while let Some((formal, actual)) = todo.pop() {
            if !seen.insert((formal, actual)) {
                continue;
            }
            if let Type::Parameter(id) = formal {
                let (label, bound) = self.contracts.parameters[&id];
                let known = if let Type::Parameter(p) = actual {
                    self.contracts.parameters[&p].1
                } else {
                    actual
                };
                if actual == Type::Void
                    || (bound != Type::Any
                        && (known == Type::Any || !self.contracts.fits(known, bound)))
                    || bindings
                        .insert(id, actual)
                        .is_some_and(|prev| prev != actual)
                {
                    return Err(at.coded(
                        "KSEM1202",
                        format!("incompatible argument for type parameter '{label}'"),
                    ));
                }
                continue;
            }
            if let Type::Union(id) = formal {
                let arms = &self.contracts.unions[id];
                if arms.contains(&Type::Null) && actual != Type::Null {
                    let inner = match actual {
                        Type::Optional(s) => s.base(),
                        Type::Union(i) if self.contracts.unions[i].contains(&Type::Null) => {
                            *self.contracts.unions[i]
                                .iter()
                                .find(|&&t| t != Type::Null)
                                .unwrap_or(&actual)
                        }
                        _ => actual,
                    };
                    if let Some(&t) = arms.iter().find(|&&t| t != Type::Null) {
                        todo.push((t, inner));
                    }
                    continue;
                }
            }
            if let (Type::Record(a), Type::Record(b)) = (formal, actual) {
                for (key, &(t, _)) in &self.interfaces.records[a].fields {
                    if let Some(&(value, _)) = self.interfaces.records[b].fields.get(key) {
                        todo.push((t, value));
                    }
                }
            }
            if std::mem::discriminant(&formal) == std::mem::discriminant(&actual) {
                todo.extend(
                    self.components(formal)
                        .into_iter()
                        .zip(self.components(actual)),
                );
            }
        }
        Ok(())
    }

    pub(super) fn substitute(
        &mut self,
        ty: Type,
        bindings: &HashMap<usize, Type>,
        at: Token<'s>,
    ) -> Result<Type, Diagnostic> {
        self.substitute_inner(ty, bindings, at, &mut HashMap::new(), 0)
    }
    fn substitute_inner(
        &mut self,
        ty: Type,
        bindings: &HashMap<usize, Type>,
        at: Token<'s>,
        memo: &mut HashMap<Type, Type>,
        depth: usize,
    ) -> Result<Type, Diagnostic> {
        if let Some(&result) = memo.get(&ty) {
            return Ok(result);
        }
        if depth > 64 {
            return Err(at.error("generic substitution exceeds 64 levels"));
        }
        if let Type::Parameter(id) = ty {
            return Ok(bindings.get(&id).copied().unwrap_or(ty));
        }
        let original = self.components(ty);
        if original.is_empty() {
            return Ok(ty);
        }
        let mut args = original
            .iter()
            .map(|&t| self.substitute_inner(t, bindings, at, memo, depth + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let result = if args == original {
            ty
        } else {
            match ty {
                Type::List(_) => self.contracts.list(args[0]),
                Type::Future(_) => self.contracts.future(args[0]),
                Type::Union(_) => self.contracts.union(args),
                Type::Func(_) => {
                    let ret = args.pop().unwrap();
                    Type::Func(self.contracts.signature(args, ret))
                }
                Type::Class(id) => {
                    let base = self.classes.id(self.classes.name(id)).unwrap();
                    Type::Class(self.class_instance(base, args, at)?)
                }
                Type::Record(id) => {
                    let name = self.interfaces.name(id).unwrap().0;
                    Type::Record(self.instantiate_interface(Token { text: name, ..at }, args)?)
                }
                _ => ty,
            }
        };
        memo.insert(ty, result);
        Ok(result)
    }
}
