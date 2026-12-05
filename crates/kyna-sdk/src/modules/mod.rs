//! Load file modules in dependency order and resolve their names before native compilation.
mod cache;
mod imports;
mod loader;
mod package;
mod resolution;
mod scopes;
mod source_map;
use crate::{Diagnostic, DiagnosticReport, SourceToken};
use loader::Loader;
use std::{
    collections::HashMap,
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
    process::ExitStatus,
};

#[derive(Debug)]
pub struct ModuleError<D = Diagnostic> {
    pub file: PathBuf,
    pub code: &'static str,
    pub diagnostic: Box<D>,
    pub end_line: usize,
    pub end_column: usize,
}
impl<D: fmt::Display> fmt::Display for ModuleError<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file.display(), self.diagnostic)
    }
}
impl<D: fmt::Debug + fmt::Display> std::error::Error for ModuleError<D> {}

/// A module diagnostic that retains structured secondary source locations.
pub type ModuleReport = ModuleError<DiagnosticReport>;

impl ModuleReport {
    fn into_error(self) -> ModuleError {
        let Self {
            file,
            code,
            diagnostic,
            end_line,
            end_column,
        } = self;
        ModuleError {
            file,
            code,
            diagnostic: Box::new(diagnostic.into_primary()),
            end_line,
            end_column,
        }
    }
}

fn issue(
    file: &Path,
    t: SourceToken<'_>,
    code: &'static str,
    message: impl Into<String>,
) -> ModuleReport {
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
        diagnostic: Box::new(
            Diagnostic {
                code,
                message: message.into(),
                start: t.offset,
                end: t.offset + t.text.len(),
                line: t.line,
                column: t.column,
            }
            .into(),
        ),
    }
}

#[derive(Default)]
pub struct ModuleOptions {
    pub paths: Vec<PathBuf>,
    /// Project dependency import names and their package directories.
    pub packages: HashMap<String, PathBuf>,
    pub overlays: HashMap<PathBuf, String>,
}

pub struct ModuleProgram {
    program: kyna_compiler::CheckedProgram,
    inputs: Vec<PathBuf>,
    entry_declarations: Option<Vec<kyna_compiler::Declaration>>,
}

impl ModuleProgram {
    /// Check the supplied entry text, resolving its imports relative to the named file.
    pub fn check(file: &Path, text: &str, options: &ModuleOptions) -> Result<Self, ModuleError> {
        Self::check_with_package_roots(file, text, options, &HashMap::new())
    }

    /// Check an entry with its project's declared dependency roots.
    /// A root of `None` means the dependency is declared but has no resolved installation.
    /// Explicit package roots in `options` take precedence.
    pub fn check_with_package_roots(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
        package_roots: &HashMap<String, Option<PathBuf>>,
    ) -> Result<Self, ModuleError> {
        Self::check_report_with_package_roots(file, text, options, package_roots)
            .map_err(ModuleReport::into_error)
    }

    /// Check a source entry and preserve structured secondary source locations.
    pub fn check_report(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
    ) -> Result<Self, ModuleReport> {
        Self::check_report_with_package_roots(file, text, options, &HashMap::new())
    }

    /// Check a source entry with declared dependency roots and structured source locations.
    pub fn check_report_with_package_roots(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
        package_roots: &HashMap<String, Option<PathBuf>>,
    ) -> Result<Self, ModuleReport> {
        let has_modules = (text.contains("import") || text.contains("export"))
            && crate::tokenize(text)
                .iter()
                .any(|t| matches!(t.kind, "import" | "export"));
        if !has_modules && !file.is_dir() && !package::declaration(file) {
            let mut program = kyna_compiler::compile_report(text).map_err(|mut diagnostic| {
                if let Some(origin) = &mut diagnostic.binding_origin {
                    origin.file = file.to_string_lossy().into_owned();
                }
                let end = &text.as_bytes()[..diagnostic.end];
                let end_line = 1 + end.iter().filter(|b| **b == b'\n').count();
                let end_column = end
                    .iter()
                    .rposition(|b| *b == b'\n')
                    .map_or(end.len() + 1, |i| end.len() - i);
                ModuleError {
                    file: file.to_owned(),
                    code: diagnostic.code,
                    diagnostic: Box::new(diagnostic),
                    end_line,
                    end_column,
                }
            })?;
            program.map_source_locations(|site| site.file = file.to_string_lossy().into_owned());
            return Ok(Self {
                program,
                inputs: vec![canonical(file)],
                entry_declarations: None,
            });
        }
        let mut loader = Loader::new(options, package_roots);
        if file.is_dir() {
            loader.directory(&canonical(file))?;
        } else {
            loader.visit(&canonical(file), text)?;
        }
        let mut program =
            kyna_compiler::compile_linked(&loader.output.code, &loader.output.file_starts)
                .map_err(|d| loader.remap(loader.output.map(d)))?;
        program.map_source_locations(|site| {
            let mapped = loader.remap(
                loader.output.map(
                    Diagnostic {
                        code: "",
                        message: String::new(),
                        start: site.start,
                        end: site.end,
                        line: site.line,
                        column: site.column,
                    }
                    .into(),
                ),
            );
            site.file = mapped.file.to_string_lossy().into_owned();
            site.line = mapped.diagnostic.line;
            site.column = mapped.diagnostic.column;
            site.start = mapped.diagnostic.start;
            site.end = mapped.diagnostic.end;
        });
        loader.publish_caches();
        let runtime = loader.runtime_modules(&canonical(file));
        program.retain_initializers(|at| {
            let (path, offset) = loader.output.module_at(at);
            runtime.contains(path) && !package::declaration(loader.source_path(path, offset))
        });
        let declarations = loader
            .output
            .entry_declarations(text, program.declarations());
        Ok(Self {
            program,
            entry_declarations: Some(declarations),
            inputs: loader.inputs(),
        })
    }
    pub fn declarations(&self) -> &[kyna_compiler::Declaration] {
        self.entry_declarations
            .as_deref()
            .unwrap_or_else(|| self.program.declarations())
    }
    pub fn hir(&self) -> String {
        self.program.hir()
    }
    pub fn mir(&self) -> Result<String, String> {
        self.program.mir()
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
    /// Keep the compiled executable available for the duration of the callback.
    pub fn with_executable<T>(
        &self,
        execute: impl FnOnce(&Path) -> Result<T, String>,
    ) -> Result<T, String> {
        crate::with_executable(|path| self.build(path), execute)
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
