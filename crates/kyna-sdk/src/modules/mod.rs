//! Load file modules in dependency order and resolve their names before native compilation.
mod imports;
mod loader;
mod source_map;
use crate::{Diagnostic, SourceToken};
use loader::Loader;
use std::{
    collections::HashMap,
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
    process::ExitStatus,
};

#[derive(Debug)]
pub struct ModuleError {
    pub file: PathBuf,
    pub code: &'static str,
    pub diagnostic: Diagnostic,
    pub end_line: usize,
    pub end_column: usize,
}
impl fmt::Display for ModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file.display(), self.diagnostic)
    }
}
impl std::error::Error for ModuleError {}

fn issue(
    file: &Path,
    t: SourceToken<'_>,
    code: &'static str,
    message: impl Into<String>,
) -> ModuleError {
    let mut end_line = t.line;
    let mut end_column = t.column;
    for b in t.text.bytes() {
        if b == b'\n' {
            end_line += 1;
            end_column = 1
        } else {
            end_column += 1
        }
    }
    ModuleError {
        file: file.to_owned(),
        code,
        end_line,
        end_column,
        diagnostic: Diagnostic {
            code,
            message: message.into(),
            start: t.offset,
            end: t.offset + t.text.len(),
            line: t.line,
            column: t.column,
        },
    }
}

#[derive(Default)]
pub struct ModuleOptions {
    pub paths: Vec<PathBuf>,
    pub overlays: HashMap<PathBuf, String>,
}

pub struct ModuleProgram {
    program: kyna_compiler::CheckedProgram,
    inputs: Vec<PathBuf>,
}

impl ModuleProgram {
    /// Check the supplied entry text, resolving its imports relative to the named file.
    pub fn check(file: &Path, text: &str, options: &ModuleOptions) -> Result<Self, ModuleError> {
        let has_modules = (text.contains("import") || text.contains("export"))
            && crate::tokenize(text)
                .iter()
                .any(|t| matches!(t.kind, "import" | "export"));
        if !has_modules {
            let program = kyna_compiler::compile(text).map_err(|diagnostic| {
                let end = &text.as_bytes()[..diagnostic.end];
                let end_line = 1 + end.iter().filter(|b| **b == b'\n').count();
                let end_column = end
                    .iter()
                    .rposition(|b| *b == b'\n')
                    .map_or(end.len() + 1, |i| end.len() - i);
                ModuleError {
                    file: file.to_owned(),
                    code: diagnostic.code,
                    diagnostic,
                    end_line,
                    end_column,
                }
            })?;
            return Ok(Self {
                program,
                inputs: vec![canonical(file)],
            });
        }
        let mut loader = Loader::new(options);
        loader.visit(&canonical(file), text)?;
        let program =
            kyna_compiler::compile(&loader.output.code).map_err(|d| loader.output.map(d))?;
        Ok(Self {
            program,
            inputs: loader.output.files,
        })
    }
    pub fn build(&self, path: &Path) -> Result<(), String> {
        if self.inputs.contains(&canonical(path)) {
            return Err(
                "source and output refer to the same file; choose another output with -o".into(),
            );
        }
        self.program.build(path)
    }
    pub fn export_gui_project(&self, directory: &Path) -> Result<(), String> {
        self.program.export_gui_project(directory)
    }
    pub fn run(&self, args: &[OsString]) -> Result<ExitStatus, String> {
        crate::run_temporary(args, |path| self.build(path))
    }
}

pub fn canonical(path: &Path) -> PathBuf {
    if let Ok(path) = path.canonicalize() {
        return path;
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        if let Ok(parent) = parent.canonicalize() {
            return parent.join(name);
        }
    }
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}
