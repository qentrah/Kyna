//! Checks a Kyna source unit and builds standalone executables for the local host.
mod backend;
mod build_cache;
mod evaluator;
mod frontend;
pub use evaluator::{Session, SubmissionError};
mod gui_project;
pub mod host;
pub mod source;

pub use frontend::{Declaration, Diagnostic as DiagnosticReport, IdentifierType, SourceLocation};
use std::{fmt, path::Path};

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for Diagnostic {}

pub fn check(source: &str) -> Result<(), String> {
    check_detailed(source).map_err(|error| error.to_string())
}

/// Check source and preserve the first diagnostic's byte range for editor integrations.
pub fn check_detailed(source: &str) -> Result<(), Diagnostic> {
    compile(source).map(|_| ())
}

pub struct CheckedProgram(frontend::Program);

pub fn compile(source: &str) -> Result<CheckedProgram, Diagnostic> {
    compile_report(source).map_err(DiagnosticReport::into_primary)
}

#[doc(hidden)]
pub fn compile_report(source: &str) -> Result<CheckedProgram, DiagnosticReport> {
    frontend::parse(source).map(CheckedProgram)
}

/// Compile SDK-linked source with file-local bundled imports.
/// `file_starts` contains the sorted byte offsets of the linked source files.
#[doc(hidden)]
pub fn compile_linked(
    source: &str,
    file_starts: &[usize],
) -> Result<CheckedProgram, DiagnosticReport> {
    frontend::parse_linked(source, file_starts).map(CheckedProgram)
}

pub use backend::wasm::WasmError;
#[doc(hidden)]
pub fn compile_with_types(
    source: &str,
    starts: &[usize],
) -> Result<CheckedProgram, DiagnosticReport> {
    frontend::inspect(source, starts).map(CheckedProgram)
}
impl CheckedProgram {
    pub fn identifier_types(&self) -> &[IdentifierType] {
        &self.0.identifiers
    }

    /// Build a standalone WebAssembly library with explicit scalar and float snapshot exports.
    pub fn build_wasm(&self, output: &Path, exports: &[&str]) -> Result<(), WasmError> {
        self.build_linked_wasm(output, exports, None)
    }

    #[doc(hidden)]
    pub fn build_linked_wasm(
        &self,
        output: &Path,
        exports: &[&str],
        entry: Option<(&[Declaration], &str)>,
    ) -> Result<(), WasmError> {
        backend::wasm::build(&self.0, output, exports, entry)
    }

    pub fn map_source_locations(&mut self, mut map: impl FnMut(&mut SourceLocation)) {
        for item in &mut self.0.identifiers {
            map(&mut item.location);
            map(&mut item.declaration);
        }
        self.0.identifiers.sort_by(|a, b| {
            a.location
                .file
                .cmp(&b.location.file)
                .then(a.location.start.cmp(&b.location.start))
        });
        for site in &mut self.0.sites {
            map(site);
        }
    }

    /// Keep executable top-level statements from the modules loaded at runtime.
    pub fn retain_initializers(&mut self, include: impl Fn(usize) -> bool) {
        let mut offsets = self.0.body_offsets.iter();
        self.0.body.retain(|_| include(*offsets.next().unwrap()));
        self.0.body_offsets.retain(|&at| include(at));
    }

    pub fn declarations(&self) -> &[Declaration] {
        &self.0.declarations
    }

    /// Render resolved functions and the typed operations that drive native emission.
    pub fn hir(&self) -> String {
        let mut listing = String::new();
        use std::fmt::Write;
        for (id, f) in self.0.functions.iter().enumerate() {
            writeln!(
                listing,
                "function @{id} {:?} -> {:?} {:#?}",
                f.params, f.result, f.body
            )
            .unwrap();
        }
        writeln!(listing, "module {:#?}", self.0.body).unwrap();
        listing
    }

    /// Ask the installed Rust compiler for the middle representation of this program.
    pub fn mir(&self) -> Result<String, String> {
        backend::mir(&self.0)
    }

    pub fn export_gui_project(&self, directory: &Path) -> Result<(), String> {
        backend::export_gui(&self.0, directory)
    }

    pub fn build(&self, output: &Path) -> Result<(), String> {
        self.build_with_phases(output, |_| {})
    }
    /// Notify a caller when a native build stage completes.
    pub fn build_with_phases(&self, output: &Path, phase: impl FnMut(&str)) -> Result<(), String> {
        backend::build(&self.0, output, phase)
    }
}

/// Compile with the local Rust toolchain. The destination directory must exist.
/// An existing executable is replaced only when compilation succeeds.
pub fn build(source: &str, output: &Path) -> Result<(), String> {
    compile(source)
        .map_err(|error| error.to_string())?
        .build(output)
}

/// Export a complete Cargo GUI application suitable for host or Android packaging.
pub fn export_gui_project(source: &str, directory: &Path) -> Result<(), String> {
    let program = frontend::parse(source).map_err(|e| e.to_string())?;
    backend::export_gui(&program, directory)
}
