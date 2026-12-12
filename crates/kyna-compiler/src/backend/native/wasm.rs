//! Scalar ABI with checked copies of explicitly exported float arrays.
mod validate;
use super::{BuildDir, Program};
use crate::frontend::{Declaration, SourceLocation, Type};
use crate::Diagnostic;
use std::{collections::HashSet, fmt::Write, fs, path::Path, process::Command};

#[derive(Debug)]
pub struct WasmError {
    pub file: Option<String>,
    pub diagnostic: Diagnostic,
}
impl std::fmt::Display for WasmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.diagnostic.fmt(f)
    }
}
impl std::error::Error for WasmError {}
impl WasmError {
    fn at(site: Option<&SourceLocation>, code: &'static str, message: String) -> Self {
        Self {
            file: site.map(|s| s.file.clone()),
            diagnostic: Diagnostic {
                code,
                message,
                start: site.map_or(0, |s| s.start),
                end: site.map_or(0, |s| s.end),
                line: site.map_or(1, |s| s.line),
                column: site.map_or(1, |s| s.column),
            },
        }
    }
    fn build(err: impl std::fmt::Display) -> Self {
        Self::at(None, "KWASM1003", err.to_string())
    }
}
fn scalar(t: Type) -> Option<&'static str> {
    match t {
        Type::Int => Some("i64"),
        Type::Float => Some("f64"),
        Type::Bool => Some("i32"),
        _ => None,
    }
}

fn wrappers(
    program: &Program,
    names: &[&str],
    entry: Option<(&[Declaration], &str)>,
) -> Result<String, WasmError> {
    let (declarations, prefix) = entry.unwrap_or((&program.declarations, ""));
    let mut code = String::from(
        "std::thread_local! {
            static STATE: rt::Globals = {
                let globals = rt::Globals::default();
                initialize::<false>(&globals);
                globals
            };
        }\n",
    );
    let mut snapshot = false;
    let mut seen = HashSet::new();
    if names.is_empty() {
        return Err(WasmError::at(
            None,
            "KWASM1001",
            "specify at least one --export function".into(),
        ));
    }
    for &name in names {
        let declaration = declarations
            .iter()
            .find(|d| d.kind == "function" && d.name == name);
        let error = |message: String| {
            let mut err = WasmError::at(None, "KWASM1001", message);
            if let Some(d) = declaration {
                err.diagnostic.start = d.offset;
                err.diagnostic.end = d.offset + name.len();
                err.diagnostic.line = d.line;
                err.diagnostic.column = d.column;
            }
            err
        };
        if !seen.insert(name) {
            return Err(error(format!("duplicate WebAssembly export '{name}'")));
        }
        if name == "memory" || name.starts_with("__") {
            return Err(error(format!("reserved WebAssembly export '{name}'")));
        }
        let linked = format!("{prefix}{name}");
        let (id, function) = program
            .functions
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == linked && declaration.is_some())
            .ok_or_else(|| error(format!("no entry function '{name}' to export")))?;
        let invalid = || {
            error(format!("'{name}' requires int, float or bool parameters and a scalar, void or array<float> result for WebAssembly"))
        };
        write!(
            code,
            "#[export_name={name:?}] pub extern \"C\" fn export_{id}("
        )
        .unwrap();
        let mut args = String::new();
        for (index, &ty) in function.params.iter().enumerate() {
            write!(code, "p{index}:{},", scalar(ty).ok_or_else(invalid)?).unwrap();
            let arg = match ty {
                Type::Float => format!("rt::Float(p{index})"),
                Type::Bool => format!("p{index}!=0"),
                _ => format!("p{index}"),
            };
            write!(args, ",{arg}").unwrap();
        }
        if matches!(function.result, Type::List(index) if program.array_elements[index] == Type::Float)
        {
            snapshot = true;
            writeln!(code, "capacity:i64)->i64 {{STATE.with(|g|snapshot_f64(f{id}::<false>(g,0{args}),capacity))}}").unwrap();
            continue;
        }
        let result = if function.result == Type::Void {
            "()"
        } else {
            scalar(function.result).ok_or_else(invalid)?
        };
        let convert = match function.result {
            Type::Float => ".0",
            Type::Bool => " as i32",
            Type::Void => ";",
            _ => "",
        };
        writeln!(
            code,
            ")-> {result} {{STATE.with(|g|{{ f{id}::<false>(g,0{args}){convert} }})}}"
        )
        .unwrap();
    }
    if snapshot {
        code.push_str(include_str!("wasm/snapshot.rs.in"));
    }
    Ok(code)
}

pub(crate) fn build(
    program: &Program,
    output: &Path,
    names: &[&str],
    entry: Option<(&[Declaration], &str)>,
) -> Result<(), WasmError> {
    validate::check(program)?;
    let exports = wrappers(program, names, entry)?;
    let mut source = super::super::emit_library(program);
    source.append_runtime();
    source.push_str(&exports);
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = BuildDir::create(parent).map_err(WasmError::build)?;
    let input = dir.0.join("library.rs");
    let binary = dir.0.join("library.wasm");
    fs::write(&input, source.code).map_err(WasmError::build)?;
    let mut rustc = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    super::omit_error_handlers(&mut rustc);
    rustc.args([
        "--edition=2021",
        "--crate-type=cdylib",
        "--target=wasm32-unknown-unknown",
        "-Copt-level=3",
        "-Clto=fat",
        "-Cstrip=symbols",
        "-Awarnings",
    ]);
    if let Some(home) = std::env::home_dir() {
        rustc
            .arg("--remap-path-prefix")
            .arg(format!("{}=home", home.display()));
    }
    // Panic locations otherwise embed the staging directory, including the
    // current process ID. Apply this more specific rule after the home rule.
    let mut staging = dir.0.as_os_str().to_owned();
    staging.push("=kyna");
    rustc.arg("--remap-path-prefix").arg(staging);
    let result = rustc
        .arg("-o")
        .arg(&binary)
        .arg("--")
        .arg(&input)
        .output()
        .map_err(WasmError::build)?;
    if !result.status.success() {
        let msg = String::from_utf8_lossy(&result.stderr);
        let hint = if msg.contains("E0463") {
            "Install the target with rustup target add wasm32-unknown-unknown. "
        } else {
            ""
        };
        return Err(WasmError::build(format!(
            "{hint}WebAssembly compilation failed: {msg}"
        )));
    }
    fs::rename(binary, output).map_err(WasmError::build)
}
