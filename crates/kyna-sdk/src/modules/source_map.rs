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
    pub(super) file_starts: Vec<usize>,
}

impl Sources {
    pub(super) fn origin_count(&self) -> usize {
        self.origins.len()
    }

    pub(super) fn mark_files(&mut self, first: usize, offsets: impl Iterator<Item = usize>) {
        let origins = &self.origins[first..];
        for start in offsets {
            let index = origins.partition_point(|origin| origin.start < start);
            if let Some(origin) = origins.get(index) {
                self.file_starts.push(origin.offset);
            }
        }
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
    pub(super) fn module_at(&self, at: usize) -> (&std::path::Path, usize) {
        let i = self
            .origins
            .partition_point(|origin| origin.offset <= at)
            .saturating_sub(1);
        (&self.files[self.origins[i].module], self.origins[i].start)
    }
    fn origin_at(&self, offset: usize) -> &Origin {
        let i = self
            .origins
            .partition_point(|origin| origin.offset <= offset)
            .saturating_sub(1);
        &self.origins[i]
    }

    pub(super) fn map(&self, mut d: Diagnostic) -> ModuleError {
        let at = self.origin_at(d.start);
        if let Some(binding) = &mut d.binding_origin {
            let at = self.origin_at(binding.start);
            binding.file = self.files[at.module].to_string_lossy().into_owned();
            binding.start = at.start;
            binding.end = at.end;
            binding.line = at.line;
            binding.column = at.column;
        }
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
                ..d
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
            .filter(|(_, t)| t.kind == "import")
        {
            if let Ok(import) = super::imports::parse(&tokens, i) {
                let name = match import.names {
                    super::imports::Imported::Namespace(alias) => alias,
                    _ => "",
                };
                result.push(Declaration {
                    kind: "import",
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
