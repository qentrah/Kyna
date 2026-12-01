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
}

impl Sources {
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
    pub(super) fn map(&self, d: Diagnostic) -> ModuleError {
        let i = self
            .origins
            .partition_point(|origin| origin.offset <= d.start)
            .saturating_sub(1);
        let at = &self.origins[i];
        ModuleError {
            file: self.files[at.module].clone(),
            code:d.code,
            end_line: at.line,
            end_column: at.column + at.end - at.start,
            diagnostic: Diagnostic {
                code:d.code,
                message: d.message,
                start: at.start,
                end: at.end,
                line: at.line,
                column: at.column,
            },
        }
    }
}
