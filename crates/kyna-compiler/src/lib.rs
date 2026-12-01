//! Checks a Kyna source unit and builds standalone executables for the local host.
mod backend;
mod frontend;
mod gui_project;
pub mod source;

pub use frontend::Diagnostic;
use std::path::Path;

pub fn check(source: &str) -> Result<(), String> {
    check_detailed(source).map_err(|error| error.to_string())
}

/// Check source and preserve the first diagnostic's byte range for editor integrations.
pub fn check_detailed(source: &str) -> Result<(), Diagnostic> {
    compile(source).map(|_| ())
}

pub struct CheckedProgram(frontend::Program);

pub fn compile(source: &str) -> Result<CheckedProgram, Diagnostic> {
    frontend::parse(source).map(CheckedProgram)
}

impl CheckedProgram {
    pub fn export_gui_project(&self, directory: &Path) -> Result<(), String> {
        backend::export_gui(&self.0, directory)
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
