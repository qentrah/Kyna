//! Contextual checks and source paths for freshly constructed array literals.
use super::lexer::decode_string;
use super::parser::Parser;
use super::{Diagnostic, Type};
use std::fmt::Write;
use std::ops::Range;

pub(super) enum Literal {
    Array(Vec<LiteralValue>),
    Object(Vec<(usize, LiteralValue)>),
}

pub(super) struct LiteralValue {
    pub ty: Type,
    pub tokens: Range<usize>,
    pub literal: Option<Literal>,
}

impl Literal {
    // Only a fresh field expression carries literal metadata. Identifiers
    // have none, even when their initial value was an empty array.
    pub(super) fn field(&self, parser: &Parser<'_>, name: &str) -> Option<&Literal> {
        let Self::Object(fields) = self else {
            return None;
        };
        fields.iter().find_map(|(key, value)| {
            let literal = value.literal.as_ref()?;
            let token = parser.token_at(*key).text;
            (token == name || token.starts_with('"') && decode_string(token) == name)
                .then_some(literal)
        })
    }

    // Fresh array elements are already boxed. Apply the same structural check
    // used for an individual record, but never widen an existing mutable list.
    pub(super) fn fits_array(&self, parser: &Parser<'_>, expected: Type) -> bool {
        let (Self::Array(items), Type::List(id)) = (self, expected) else {
            return false;
        };
        let element = parser.contracts.elements[id];
        items.iter().all(|item| {
            item.ty == element
                || match (item.ty, element) {
                    (Type::Record(actual), Type::Record(required)) => {
                        parser.record_literal_fits(actual, required, item.literal.as_ref())
                    }
                    (_, Type::List(_)) => item
                        .literal
                        .as_ref()
                        .is_some_and(|lit| lit.fits_array(parser, element)),
                    _ => false,
                }
        })
    }

    pub fn mismatch(
        &self,
        parser: &Parser<'_>,
        expected: Type,
        path: &mut String,
        in_array: bool,
    ) -> Option<Diagnostic> {
        match (self, expected) {
            (Self::Array(items), Type::List(id)) => {
                let element = parser.contracts.elements[id];
                for (index, item) in items.iter().enumerate() {
                    let parent = path.len();
                    write!(path, "[{index}]").unwrap();
                    if let Some(error) = item.mismatch(parser, element, path, true) {
                        return Some(error);
                    }
                    path.truncate(parent);
                }
            }
            (Self::Object(members), Type::Record(id)) => {
                let record = &parser.interfaces.records[id];
                for (key, value) in members {
                    let spelling = parser.token_at(*key).text;
                    let decoded;
                    let name = if spelling.starts_with('"') {
                        decoded = decode_string(spelling);
                        decoded.as_str()
                    } else {
                        spelling
                    };
                    let named = record.fields.get(name).map(|&(ty, _)| ty);
                    let indexed = record.indexes.first().map(|&(_, ty)| ty);
                    if let Some(field) = named.or(indexed) {
                        let parent = path.len();
                        if !path.is_empty() {
                            path.push('.');
                        }
                        path.push_str(name);
                        if let Some(error) =
                            value.mismatch(parser, field, path, in_array || indexed.is_some())
                        {
                            return Some(error);
                        }
                        path.truncate(parent);
                    }
                }
            }
            _ => {}
        }
        None
    }
}

impl LiteralValue {
    fn mismatch(
        &self,
        parser: &Parser<'_>,
        expected: Type,
        path: &mut String,
        in_array: bool,
    ) -> Option<Diagnostic> {
        if parser.contracts.fits(self.ty, expected)
            || matches!((self.ty, expected), (Type::Record(actual), Type::Record(expected)) if parser.record_fits(actual, expected))
        {
            return None;
        }
        // An absent member has no token. Point at the containing object and
        // include the missing field in the path, preserving existing errors
        // for non-array bindings and nonliteral assignments.
        if let (true, Some(Literal::Object(_)), Type::Record(actual), Type::Record(required)) =
            (in_array, &self.literal, self.ty, expected)
        {
            let fields = &parser.interfaces.records[actual].fields;
            for (name, (ty, optional)) in &parser.interfaces.records[required].fields {
                if !optional && !fields.contains_key(name) {
                    let expected = parser.literal_type_name(*ty);
                    let mut error = parser.token_at(self.tokens.start).error(format!(
                        "{path}.{name}: missing required field of type {expected}"
                    ));
                    let last = parser.token_at(self.tokens.end - 1);
                    error.end = last.offset + last.text.len();
                    return Some(error);
                }
            }
        }
        match (&self.literal, expected) {
            (Some(literal @ Literal::Array(_)), Type::List(_))
            | (Some(literal @ Literal::Object(_)), Type::Record(_)) => {
                return literal.mismatch(parser, expected, path, in_array);
            }
            _ => {}
        }
        if !in_array {
            return None;
        }
        let expected = parser.literal_type_name(expected);
        let actual = parser.literal_type_name(self.ty);
        let mut error = parser
            .token_at(self.tokens.start)
            .error(format!("{path}: expected {expected}, found {actual}"));
        let end = parser.token_at(self.tokens.end - 1);
        error.end = end.offset + end.text.len();
        Some(error)
    }
}

impl Parser<'_> {
    pub(super) fn literal_type_name(&self, ty: Type) -> String {
        match ty {
            Type::List(id) => {
                format!(
                    "array<{}>",
                    self.literal_type_name(self.contracts.elements[id])
                )
            }
            Type::Union(id) => self.contracts.unions[id]
                .iter()
                .map(|&ty| self.literal_type_name(ty))
                .collect::<Vec<_>>()
                .join(" | "),
            Type::Record(id) => {
                let Some((name, args)) = self.interfaces.name(id) else {
                    return ty.to_string();
                };
                if args.is_empty() {
                    name.to_owned()
                } else {
                    let args = args
                        .iter()
                        .map(|&ty| self.literal_type_name(ty))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{name}<{args}>")
                }
            }
            _ => ty.to_string(),
        }
    }
}
