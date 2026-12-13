use super::ModuleError;
use crate::{Diagnostic, SourceToken};
use std::path::PathBuf;

struct Origin {
    offset: usize,
    module: usize,
    start: usize,
    end: usize,
    line: usize,
    column: usize,
}
#[derive(Default)]
pub(super) struct Sources {
    pub(super) code: String,
    pub(super) files: Vec<PathBuf>,
    origins: Vec<Origin>,
    members: Option<std::collections::HashMap<usize, Member>>,
}

// A qualified name is lowered to one symbol. Preserve the member's location
// for hovers while keeping the existing diagnostic anchor on the namespace.
pub(super) struct Member {
    pub offset: usize,
    pub length: usize,
    pub lines: usize,
    pub column: usize,
}

impl Sources {
    pub(super) fn track_members(&mut self) {
        self.members = Some(Default::default());
    }

    pub(super) fn member(&mut self, base: SourceToken<'_>, name: SourceToken<'_>) {
        if let Some(members) = &mut self.members {
            members.insert(
                self.code.len(),
                Member {
                    offset: name.offset - base.offset,
                    length: name.text.len(),
                    lines: name.line - base.line,
                    column: name.column,
                },
            );
        }
    }

    pub(super) fn member_at(&self, offset: usize) -> Option<&Member> {
        self.members.as_ref()?.get(&offset)
    }

    pub(super) fn token(&mut self, module: usize, t: SourceToken<'_>, spelling: &str) {
        self.origins.push(Origin {
            offset: self.code.len(),
            module,
            start: t.offset,
            end: t.offset + t.text.len(),
            line: t.line,
            column: t.column,
        });
        self.code.push_str(spelling);
        self.code.push(' ');
    }
    // Each linked unit ends with an empty EOF token. In an import-only
    // submission, the previous token is the dependency's EOF. Never insert a
    // REPL semicolon there or attribute the dependency's error to the prompt.
    pub(super) fn has_entry_code(&self) -> bool {
        self.origins
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|o| o.module == 0)
    }

    pub(super) fn module_at(&self, at: usize) -> (&std::path::Path, usize) {
        let i = self
            .origins
            .partition_point(|origin| origin.offset <= at)
            .saturating_sub(1);
        (&self.files[self.origins[i].module], self.origins[i].start)
    }
    pub(super) fn map(&self, d: Diagnostic) -> ModuleError {
        let i = self
            .origins
            .partition_point(|origin| origin.offset <= d.start)
            .saturating_sub(1);
        let at = &self.origins[i];
        let at = if i > 0 && at.module == 0 && at.start == at.end && !self.has_entry_code() {
            &self.origins[i - 1]
        } else {
            at
        };
        ModuleError {
            file: self.files[at.module].clone(),
            code: d.code,
            end_line: at.line,
            end_column: at.column + at.end - at.start,
            diagnostic: Box::new(Diagnostic {
                code: d.code,
                message: d.message,
                start: at.start,
                end: at.end,
                line: at.line,
                column: at.column,
            }),
        }
    }
}

impl Sources {
    pub(super) fn entry_declarations(
        &self,
        source: &str,
        checked: &[kyna_compiler::Declaration],
    ) -> Vec<kyna_compiler::Declaration> {
        use kyna_compiler::Declaration;
        let tokens = crate::tokenize(source);
        let mut result = Vec::new();
        for d in checked {
            let Ok(i) = self.origins.binary_search_by_key(&d.offset, |o| o.offset) else {
                continue;
            };
            let o = &self.origins[i];
            if o.module != 0 {
                continue;
            }
            let Ok(t) = tokens.binary_search_by_key(&o.start, |token| token.offset) else {
                continue;
            };
            let decoration = if matches!(d.kind, "function" | "class" | "interface" | "type") {
                2
            } else {
                1
            };
            result.push(Declaration {
                name: d
                    .name
                    .strip_prefix("__ky_module_0_")
                    .unwrap_or(&d.name)
                    .into(),
                exported: t
                    .checked_sub(decoration)
                    .is_some_and(|i| tokens[i].text == "export"),
                offset: o.start,
                line: o.line,
                column: o.column,
                end_line: o.line,
                end_column: o.column + o.end - o.start,
                ..d.clone()
            });
        }
        // Import declarations are resolved before the compiler sees the linked program.
        for (i, t) in tokens
            .iter()
            .enumerate()
            .filter(|(i, _)| super::imports::starts(&tokens, *i))
        {
            if let Ok(import) = super::imports::parse(&tokens, i, false) {
                let name = match import.names {
                    super::imports::Imported::Namespace(alias)
                    | super::imports::Imported::Builtin(alias) => alias,
                    _ => "",
                };
                result.push(Declaration {
                    kind: if t.text == "include" {
                        "include"
                    } else {
                        "import"
                    },
                    name: name.into(),
                    exported: false,
                    offset: t.offset,
                    line: t.line,
                    column: t.column,
                    end_line: t.line,
                    end_column: t.column + t.text.len(),
                });
            }
        }
        result.sort_by_key(|d| d.offset);
        result
    }
}
