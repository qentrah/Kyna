//! Load file modules in dependency order and resolve their names before native compilation.
mod cache;
mod imports;
mod loader;
mod package;
mod resolution;
mod scopes;
mod session;
mod source_map;
use crate::{Diagnostic, DiagnosticReport, SourceToken};
use loader::Loader;
pub use session::{ModuleSession, ModuleSessionError};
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
    entry_path: PathBuf,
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
        Self::check_indexed(file, text, options, package_roots, false)
    }
    pub fn check_with_types(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
    ) -> Result<Self, ModuleError> {
        Self::check_indexed(file, text, options, &HashMap::new(), true)
            .map_err(ModuleReport::into_error)
    }
    /// All checked uses and declarations, including dependencies.
    pub fn identifier_types(&self) -> &[crate::IdentifierType] {
        self.program.identifier_types()
    }

    /// Query a zero-based UTF-8 byte offset within the original document.
    pub fn type_at(&self, file: &Path, byte: usize) -> Option<&crate::IdentifierType> {
        let identifiers = self.identifier_types();
        let lookup = |path: &Path| {
            let name = path.to_string_lossy();
            let next = identifiers.partition_point(|info| {
                (info.location.file.as_str(), info.location.start) <= (name.as_ref(), byte)
            });
            let info = identifiers.get(next.checked_sub(1)?)?;
            (info.location.file == name && byte < info.location.end).then_some(info)
        };
        lookup(file).or_else(|| lookup(&canonical(file)))
    }

    pub fn check_indexed(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
        package_roots: &HashMap<String, Option<PathBuf>>,
        types: bool,
    ) -> Result<Self, ModuleReport> {
        // Keep the entry tokens for both linking and declaration locations.
        // Ordinary scripts still go straight to the compiler.
        let directory = file.is_dir();
        let required = directory || package::declaration(file);
        let entry = (required
            || text.contains("import")
            || text.contains("export")
            || text.contains("include"))
        .then(|| crate::tokenize(text))
        .filter(|tokens| {
            required
                || tokens
                    .iter()
                    .enumerate()
                    .any(|(i, t)| t.kind == "export" || imports::starts(tokens, i))
        });
        let Some(tokens) = entry else {
            let mut program = if types {
                kyna_compiler::compile_with_types(text, &[])
            } else {
                kyna_compiler::compile_report(text)
            }
            .map_err(|mut diagnostic| {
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
                entry_path: file.to_owned(),
                entry_declarations: None,
            });
        };
        let mut loader = Loader::new(options, package_roots);
        if directory {
            loader.directory(&canonical(file))?;
        } else {
            loader.visit(&canonical(file), text, &tokens)?;
        }
        let mut program = (if types {
            kyna_compiler::compile_with_types
        } else {
            kyna_compiler::compile_linked
        })(&loader.output.code, &loader.output.file_starts)
        .map_err(|d| loader.remap(loader.output.map(d)))?;
        program.map_source_locations(|site| loader.map_location(site));
        loader.publish_caches();
        let runtime = loader.runtime_modules(&canonical(file));
        program.retain_initializers(|at| {
            let (path, offset) = loader.output.module_at(at);
            runtime.contains(path) && !package::declaration(loader.source_path(path, offset))
        });
        let declarations = loader
            .output
            .entry_declarations(&tokens, program.declarations());
        Ok(Self {
            program,
            entry_path: file.to_owned(),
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
        self.build_with_phases(path, |_| {})
    }
    /// Report native stage boundaries without changing publication checks.
    pub fn build_with_phases(&self, path: &Path, phase: impl FnMut(&str)) -> Result<(), String> {
        if self.inputs.contains(&canonical(path)) {
            return Err(
                "source and output refer to the same file; choose another output with -o".into(),
            );
        }
        self.program.build_with_phases(path, phase)
    }
    /// Build a WebAssembly library, exporting only functions from this entry.
    pub fn build_wasm(&self, output: &Path, exports: &[&str]) -> Result<(), ModuleReport> {
        if self.inputs.contains(&canonical(output)) {
            let d = Diagnostic {
                code: "KWASM1003",
                message: "source and output refer to the same file; choose another output with -o"
                    .into(),
                line: 1,
                column: 1,
                start: 0,
                end: 0,
            };
            return Err(ModuleReport {
                file: output.into(),
                code: d.code,
                end_line: 1,
                end_column: 1,
                diagnostic: Box::new(d.into()),
            });
        }
        self.program
            .build_linked_wasm(
                output,
                exports,
                self.entry_declarations
                    .as_deref()
                    .map(|d| (d, source_map::ENTRY_PREFIX)),
            )
            .map_err(|e| {
                let d = e.diagnostic;
                ModuleReport {
                    file: e
                        .file
                        .map(PathBuf::from)
                        .unwrap_or_else(|| self.entry_path.clone()),
                    code: d.code,
                    end_line: d.line,
                    end_column: d.column + d.end.saturating_sub(d.start),
                    diagnostic: Box::new(d.into()),
                }
            })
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
