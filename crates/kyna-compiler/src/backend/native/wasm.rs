//! Scalar ABI with checked copies of explicitly exported float arrays.
mod exports;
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
        Type::Int | Type::Narrow(_) => Some("i64"),
        Type::U64 => Some("u64"),
        Type::F32 => Some("f32"),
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
    let mut buffers = false;
    for (ordinal, &name) in names.iter().enumerate() {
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
        if matches!(name, "memory" | "kyna_bytes_ptr" | "kyna_bytes_reserve")
            || name.starts_with("kyna_host_")
            || name.starts_with("__")
        {
            return Err(error(format!("reserved WebAssembly export '{name}'")));
        }
        let linked = format!("{prefix}{name}");
        let (id, f) = program
            .functions
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == linked && declaration.is_some())
            .ok_or_else(|| error(format!("no entry function '{name}' to export")))?;
        let invalid = || {
            error(format!("'{name}' requires scalar, str or bytes parameters and a scalar, str, bytes, void or array<float> result for WebAssembly"))
        };
        write!(
            code,
            "#[export_name=\"__kyna_export_{ordinal}\"] pub extern \"C\" fn export_{id}("
        )
        .unwrap();
        let mut args = String::new();
        for (i, &ty) in f.params.iter().enumerate() {
            if matches!(ty, Type::Bytes | Type::Text) {
                buffers = true;
                write!(code, "offset{i}:u32,len{i}:u32,").unwrap();
                if ty == Type::Text {
                    write!(args, ",rt::utf8_decode(load_bytes(offset{i},len{i}))").unwrap();
                } else {
                    write!(args, ",load_bytes(offset{i},len{i})").unwrap();
                }
                continue;
            }
            write!(code, "a{i}:{},", scalar(ty).ok_or_else(invalid)?).unwrap();
            let arg = match ty {
                Type::Bool => format!("a{i}!=0"),
                Type::Float => format!("rt::Float(a{i})"),
                Type::U64 => format!("rt::Value::Uint(a{i})"),
                Type::F32 => format!("rt::Value::Single(a{i})"),
                Type::Narrow(w) => {
                    format!("rt::checked_width(a{i}.into(),{},{})", w.bits, w.signed)
                }
                _ => format!("a{i}"),
            };
            write!(args, ",{arg}").unwrap();
        }
        if matches!(f.result, Type::List(index) if program.array_elements[index] == Type::Float) {
            snapshot = true;
            writeln!(code, "capacity:i64)->i64 {{STATE.with(|g|snapshot_f64(f{id}::<false>(g,0{args}),capacity))}}").unwrap();
            continue;
        }
        let call = format!("f{id}::<false>(g,0{args})");
        let result = if matches!(f.result, Type::Bytes | Type::Text) {
            buffers = true;
            "u32"
        } else if f.result == Type::Void {
            "()"
        } else {
            scalar(f.result).ok_or_else(invalid)?
        };
        let body = match f.result {
            Type::Bytes => format!("store_bytes({call})"),
            Type::Text => format!("store_bytes(rt::utf8_encode({call}))"),
            Type::Void => format!("{{{call};}}"),
            Type::Bool => format!("{call} as i32"),
            Type::Float => format!("{call}.0"),
            Type::U64 => format!("match {call}{{rt::Value::Uint(x)=>x,_=>unreachable!()}}"),
            Type::F32 => format!("match {call}{{rt::Value::Single(x)=>x,_=>unreachable!()}}"),
            _ => call,
        };
        writeln!(code, ")-> {result} {{STATE.with(|g|{body})}}").unwrap();
    }
    if snapshot {
        code.push_str(include_str!("wasm/snapshot.rs.in"));
    }
    if buffers {
        code.push_str(include_str!("wasm/buffers.rs.in"));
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
    compile(source, output, names).map_err(WasmError::build)
}
fn compile(generated: super::super::Source, output: &Path, names: &[&str]) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = BuildDir::create(parent).map_err(|e| e.to_string())?;
    let input = work.0.join("library.rs");
    fs::write(&input, generated.code).map_err(|e| e.to_string())?;
    let mut binary = work.0.join("library.wasm");
    let mut cmd;
    let sysroot = std::env::var_os("KYNA_WASM_SYSROOT");
    if generated.uses_error_handlers && sysroot.is_none() {
        // The distributed wasm32 std is abort-only. Build std in the isolated
        // staging package so a caught Kyna error can unwind to its handler.
        fs::write(work.0.join("Cargo.toml"),"[package]\nname='kyna_wasm'\nversion='0.0.0'\nedition='2021'\n[workspace]\n[lib]\npath='library.rs'\ncrate-type=['cdylib']\n[profile.dev]\ndebug=0\nincremental=false\n").map_err(|e|e.to_string())?;
        cmd = Command::new("cargo");
        cmd.current_dir(&work.0)
            .args([
                "build",
                "--target",
                "wasm32-unknown-unknown",
                "-Zbuild-std=std,panic_unwind",
                "--target-dir",
                "target",
            ])
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env("RUSTC_BOOTSTRAP", "1")
            .env(
                "RUSTFLAGS",
                "-Awarnings -Cpanic=unwind -Ctarget-feature=+exception-handling",
            );
        binary = work
            .0
            .join("target/wasm32-unknown-unknown/debug/kyna_wasm.wasm");
    } else {
        cmd = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
        if let Some(root) = sysroot.filter(|_| generated.uses_error_handlers) {
            cmd.arg("--sysroot")
                .arg(root)
                .args(["-Cpanic=unwind", "-Ctarget-feature=+exception-handling"]);
        }
        if !generated.uses_error_handlers {
            super::omit_error_handlers(&mut cmd);
        }
        let mut staging = work.0.as_os_str().to_owned();
        staging.push("=kyna");
        cmd.arg("--remap-path-prefix").arg(staging);
        cmd.args([
            "--edition=2021",
            "--crate-type=cdylib",
            "--target=wasm32-unknown-unknown",
            "-Copt-level=2",
            "-Cstrip=symbols",
            "-Awarnings",
            "-o",
        ])
        .arg(&binary)
        .arg("--")
        .arg(input);
    }
    let result = cmd.output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err(format!("WebAssembly build failed (requires wasm32-unknown-unknown and rust-src for exceptions): {}",String::from_utf8_lossy(&result.stderr)));
    }
    let module = fs::read(&binary).map_err(|e| e.to_string())?;
    let renamed = exports::rename(&module, names).ok_or("missing or malformed Wasm exports")?;
    fs::write(&binary, renamed).map_err(|e| e.to_string())?;
    fs::rename(binary, output).map_err(|e| e.to_string())
}
