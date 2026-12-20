//! Optional editor index. References point at the source binding even when
//! the native representation moves a captured value into another slot.
use super::{lexer::Token, parser::Parser, SourceLocation, Type};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug)]
pub struct IdentifierType {
    pub location: SourceLocation,
    pub declaration: SourceLocation,
    pub kind: &'static str,
    pub type_name: String,
}

#[derive(Default)]
pub(super) struct Index<'s> {
    pub(super) spellings: HashMap<usize, String>,
    declarations: HashMap<usize, (Token<'s>, Type, &'static str)>,
    references: BTreeMap<usize, (Token<'s>, usize)>,
}

fn location(token: Token<'_>) -> SourceLocation {
    SourceLocation {
        file: "<source>".into(),
        start: token.offset,
        end: token.offset + token.text.len(),
        line: token.line,
        column: token.column,
    }
}

impl<'s> Parser<'s> {
    pub(super) fn declare_type(&mut self, name: Token<'s>, ty: Type, kind: &'static str) {
        if let Some(index) = &mut self.index {
            index.declarations.insert(name.offset, (name, ty, kind));
            index.references.insert(name.offset, (name, name.offset));
        }
    }

    pub(super) fn reference_type(&mut self, name: Token<'s>, declaration: usize) {
        if let Some(index) = &mut self.index {
            index.references.insert(name.offset, (name, declaration));
        }
    }

    pub(super) fn finish_index(&self) -> Vec<IdentifierType> {
        let Some(index) = &self.index else {
            return Vec::new();
        };
        let mut labels = HashMap::<Type, String>::new();
        index
            .references
            .values()
            .filter_map(|&(token, start)| {
                let &(target, ty, kind) = index.declarations.get(&start)?;
                let type_name = index.spellings.get(&start).cloned().unwrap_or_else(|| {
                    labels
                        .entry(ty)
                        .or_insert_with(|| self.describe(ty, &mut 96))
                        .clone()
                });
                Some(IdentifierType {
                    location: location(token),
                    declaration: location(target),
                    kind,
                    type_name,
                })
            })
            .collect()
    }

    // A small source can name a large tree of nested aliases. Bound expansion
    // across siblings as well as the depth of a single branch.
    pub(super) fn describe(&self, ty: Type, remaining: &mut usize) -> String {
        if *remaining == 0 {
            return "…".into();
        }
        *remaining -= 1;
        let mut list = |types: &[Type], separator: &str| {
            let mut items = Vec::new();
            for &item in types {
                if *remaining == 0 {
                    items.push("…".to_owned());
                    break;
                }
                items.push(self.describe(item, remaining));
            }
            items.join(separator)
        };
        match ty {
            Type::Parameter(id) => self.contracts.parameters[&id].0.into(),
            Type::Future(id) => format!(
                "Future<{}>",
                self.describe(self.contracts.elements[id], remaining)
            ),
            Type::List(id) => format!(
                "array<{}>",
                self.describe(self.contracts.elements[id], remaining)
            ),
            Type::Func(id) if id != usize::MAX => {
                let (params, result) = &self.contracts.signatures[id];
                format!(
                    "fn({}): {}",
                    list(params, ", "),
                    self.describe(*result, remaining)
                )
            }
            Type::Union(id) => list(&self.contracts.unions[id], " | "),
            Type::Enum(id) => self.enums.definitions[id].0.into(),
            Type::Class(id) => {
                let name = display_name(self.classes.name(id));
                if let Some(args) = self.classes.arguments(id) {
                    format!("{name}<{}>", list(args, ", "))
                } else {
                    name.into()
                }
            }
            Type::Record(id) => {
                let Some((name, args)) = self.interfaces.name(id) else {
                    return "object".into();
                };
                let name = display_name(name);
                if args.is_empty() {
                    name.into()
                } else {
                    format!("{name}<{}>", list(args, ", "))
                }
            }
            _ => ty.to_string(),
        }
    }
}

pub(crate) fn display_name(name: &str) -> &str {
    name.strip_prefix("__ky_module_")
        .and_then(|s| s.split_once('_'))
        .map_or(name, |(_, name)| name)
}
