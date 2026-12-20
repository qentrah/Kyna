use super::ModuleReport;
use crate::{DiagnosticReport, SourceToken};
use std::path::PathBuf;

pub(super) const ENTRY_PREFIX: &str = "__ky_module_0_";

mod origin;
use origin::Origin;

#[derive(Default)]
pub(super) struct Sources {
    pub(super) code: String,
    pub(super) files: Vec<PathBuf>,
    origins: Vec<Origin>,
    pub(super) file_starts: Vec<usize>,
}

impl Sources {
    pub(super) fn dependency_end(&self) -> usize {
        self.origins
            .iter()
            .find(|o| o.module == 0)
            .map_or(self.code.len(), |o| o.offset)
    }
    pub(super) fn has_entry_code(&self) -> bool {
        self.origins
            .iter()
            .any(|o| o.module == 0 && o.start < o.end)
    }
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
        let origin = origin::lookup(&self.origins, at);
        (&self.files[origin.module], origin.start)
    }

    pub(super) fn map_location(
        &self,
        site: &mut kyna_compiler::SourceLocation,
    ) -> &std::path::Path {
        let at = origin::lookup(&self.origins, site.start);
        site.start = at.start;
        site.end = at.end;
        site.line = at.line;
        site.column = at.column;
        &self.files[at.module]
    }

    pub(super) fn map(&self, mut d: DiagnosticReport) -> ModuleReport {
        let (at, last) = origin::span(&self.origins, d.start, d.end);
        let prefix = if at.module == 0 {
            ENTRY_PREFIX.to_owned()
        } else {
            format!(
                "__ky_module_m{:032x}_",
                super::cache::module_key(&self.files[at.module])
            )
        };
        if d.message.contains(&prefix) {
            d.message = d.message.replace(&prefix, "");
        }
        if let Some(binding) = &mut d.binding_origin {
            if binding.file != "<repl history>" {
                binding.file = self.map_location(binding).to_string_lossy().into_owned();
            }
        }
        d.start = at.start;
        d.end = last.end;
        d.line = at.line;
        d.column = at.column;
        ModuleReport {
            file: self.files[at.module].clone(),
            code: d.code,
            end_line: last.line,
            end_column: last.column + last.end - last.start,
            diagnostic: Box::new(d),
        }
    }
}

impl Sources {
    pub(super) fn entry_declarations(
        &self,
        tokens: &[SourceToken<'_>],
        checked: &[kyna_compiler::Declaration],
    ) -> Vec<kyna_compiler::Declaration> {
        use kyna_compiler::Declaration;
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
                name: d.name.strip_prefix(ENTRY_PREFIX).unwrap_or(&d.name).into(),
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
            .filter(|(i, _)| super::imports::starts(tokens, *i))
        {
            if let Ok(import) = super::imports::parse(tokens, i) {
                let name = match import.names {
                    super::imports::Imported::Namespace(alias) => alias,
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
