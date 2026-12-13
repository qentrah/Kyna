//! Check Kyna source or compile it to a native executable for the current host.
//!
//! ```no_run
//! use std::path::Path;
//!
//! let source = "fn double(x: int): int { return x * 2; } print(double(21));";
//! kyna_sdk::check(source)?;
//! kyna_sdk::build(source, Path::new("double"))?;
//! # Ok::<(), String>(())
//! ```

pub mod modules;
pub use kyna_compiler::{host, IdentifierType};
use std::path::Path;

/// Check the source for errors in the supported native language subset.
pub fn check(source: &str) -> Result<(), String> {
    kyna_compiler::check(source)
}

/// Build a standalone WebAssembly library with named scalar exports.
pub fn build_wasm(source: &str, output: &Path, exports: &[&str]) -> Result<(), String> {
    kyna_compiler::compile(source)
        .map_err(|e| e.to_string())?
        .build_wasm(output, exports)
        .map_err(|e| e.to_string())
}

/// Build a host executable at the requested path, returning a diagnostic on failure.
pub fn build(source: &str, output: &Path) -> Result<(), String> {
    kyna_compiler::build(source, output)
}

pub use kyna_compiler::source::{tokenize, SourceToken};

pub use kyna_compiler::{
    check_detailed, export_gui_project, Diagnostic, DiagnosticReport, Session,
};

/// Compile and run a program with the caller's working directory and standard streams.
pub fn run(
    source: &str,
    arguments: &[std::ffi::OsString],
) -> Result<std::process::ExitStatus, String> {
    run_temporary(arguments, |path| build(source, path))
}

fn run_temporary(
    arguments: &[std::ffi::OsString],
    build: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<std::process::ExitStatus, String> {
    with_executable(build, |executable| {
        std::process::Command::new(executable)
            .args(arguments)
            .status()
            .map_err(|error| format!("cannot run compiled program: {error}"))
    })
}

fn with_executable<T>(
    build: impl FnOnce(&Path) -> Result<(), String>,
    execute: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let workspace = tempfile::Builder::new()
        .prefix("kyna-run-")
        .tempdir()
        .map_err(|error| format!("cannot create a temporary run directory: {error}"))?;
    let executable = workspace
        .path()
        .join(format!("program{}", std::env::consts::EXE_SUFFIX));
    build(&executable)?;
    execute(&executable)
}
