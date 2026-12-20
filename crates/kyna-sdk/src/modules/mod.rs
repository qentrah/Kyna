//! Load file modules in dependency order and resolve their names before native compilation.
mod cache;
mod imports;
mod loader;
mod package;
mod scopes;
mod session;
mod source_map;
use crate::{Diagnostic, SourceToken};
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
pub struct ModuleError {
    pub file: PathBuf,
    pub code: &'static str,
    pub diagnostic: Box<Diagnostic>,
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
        diagnostic: Box::new(Diagnostic {
            code,
            message: message.into(),
            start: t.offset,
            end: t.offset + t.text.len(),
            line: t.line,
            column: t.column,
        }),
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
        Self::check_impl(file, text, options, false)
    }

    /// Retain a source-position type index for inspection and editor queries.
    pub fn check_with_types(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
    ) -> Result<Self, ModuleError> {
        Self::check_impl(file, text, options, true)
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

    fn check_impl(
        file: &Path,
        text: &str,
        options: &ModuleOptions,
        types: bool,
    ) -> Result<Self, ModuleError> {
        let compile = if types {
            kyna_compiler::compile_with_types
        } else {
            kyna_compiler::compile
        };
        let has_modules =
            (text.contains("import") || text.contains("export") || text.contains("include")) && {
                let tokens = crate::tokenize(text);
                tokens
                    .iter()
                    .enumerate()
                    .any(|(i, t)| t.kind == "export" || imports::starts(&tokens, i))
            };
        if !has_modules && !file.is_dir() && !package::declaration(file) {
            let mut program = compile(text).map_err(|diagnostic| {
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
            let absolute = canonical(file);
            program.map_identifier_locations(|site| {
                site.file = absolute.to_string_lossy().into_owned()
            });
            return Ok(Self {
                program,
                inputs: vec![absolute],
                entry_declarations: None,
            });
        }
        let mut loader = Loader::new(options);
        if types {
            loader.output.track_members();
        }
        if file.is_dir() {
            loader.directory(&canonical(file))?;
        } else {
            loader.visit(&canonical(file), text)?;
        }
        let mut program =
            compile(&loader.output.code).map_err(|d| loader.remap(loader.output.map(d)))?;
        let remap = |site: &mut crate::SourceLocation| {
            let mapped = loader.remap(loader.output.map(Diagnostic {
                code: "",
                message: String::new(),
                start: site.start,
                end: site.end,
                line: site.line,
                column: site.column,
            }));
            site.file = mapped.file.to_string_lossy().into_owned();
            site.line = mapped.diagnostic.line;
            site.column = mapped.diagnostic.column;
            site.start = mapped.diagnostic.start;
            site.end = mapped.diagnostic.end;
        };
        program.map_source_locations(remap);
        program.map_identifier_locations(|site| {
            let member = loader.output.member_at(site.start);
            remap(site);
            if let Some(member) = member {
                site.start += member.offset;
                site.end = site.start + member.length;
                site.line += member.lines;
                site.column = member.column;
            }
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

    pub fn build_wasm(&self, path: &Path, exports: &[&str]) -> Result<(), String> {
        if self.inputs.contains(&canonical(path)) {
            return Err("source and output refer to the same file".into());
        }
        self.program.build_wasm(path, exports)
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
