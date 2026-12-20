//! Checks a Kyna source unit and builds standalone executables for the local host.
mod backend;
mod build_cache;
mod evaluator;
mod frontend;
pub use evaluator::{Session, SubmissionError};
mod gui_project;
pub mod host;
pub mod namespaces;
pub mod source;

pub use frontend::{Declaration, Diagnostic, IdentifierType, SourceLocation};
use std::path::Path;

pub fn check(source: &str) -> Result<(), String> {
    check_detailed(source).map_err(|error| error.to_string())
}

/// Check source and preserve the first diagnostic's byte range for editor integrations.
pub fn check_detailed(source: &str) -> Result<(), Diagnostic> {
    compile(source).map(|_| ())
}

pub struct CheckedProgram(frontend::Program, Vec<IdentifierType>);

pub fn compile(source: &str) -> Result<CheckedProgram, Diagnostic> {
    frontend::parse(source).map(|program| CheckedProgram(program, Vec::new()))
}

/// Check a source unit and retain the types and declarations of resolved identifiers.
pub fn compile_with_types(source: &str) -> Result<CheckedProgram, Diagnostic> {
    let mut types = Vec::new();
    let program = frontend::inspect(source, &mut types)?;
    Ok(CheckedProgram(program, types))
}

impl CheckedProgram {
    pub fn map_source_locations(&mut self, mut map: impl FnMut(&mut SourceLocation)) {
        for site in &mut self.0.sites {
            map(site);
        }
    }

    pub fn map_identifier_locations(&mut self, mut map: impl FnMut(&mut SourceLocation)) {
        for identifier in &mut self.1 {
            map(&mut identifier.location);
            map(&mut identifier.declaration);
        }
        // Linked input order can differ from a file's original source order.
        self.1.sort_unstable_by(|left, right| {
            let (a, b) = (&left.location, &right.location);
            (&a.file, a.start).cmp(&(&b.file, b.start))
        });
    }

    pub fn identifier_types(&self) -> &[IdentifierType] {
        &self.1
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

    pub fn build_wasm(&self, output: &Path, exports: &[&str]) -> Result<(), String> {
        backend::build_wasm(&self.0, output, exports)
    }

    pub fn build(&self, output: &Path) -> Result<(), String> {
        backend::build(&self.0, output)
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
