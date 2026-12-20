//! Standalone modules share the native emitter and initialize their globals once.
mod exports;
use super::{BuildDir, Program};
use crate::frontend::Type;
use std::{collections::HashSet, fmt::Write, fs, path::Path, process::Command};

fn scalar(t: Type) -> Result<&'static str, String> {
    match t {
        Type::Int | Type::Narrow(_) => Ok("i64"),
        Type::U64 => Ok("u64"),
        Type::F32 => Ok("f32"),
        Type::Float => Ok("f64"),
        Type::Bool => Ok("i32"),
        _ => Err(format!("KWASM1002: unsupported export type {t}")),
    }
}

fn wrappers(program: &Program, names: &[&str]) -> Result<String, String> {
    if names.is_empty() {
        return Err("KWASM1001: specify at least one --export".into());
    }
    let mut code=String::from("std::thread_local!{static STATE:rt::Globals={let g=rt::Globals::default();initialize::<false>(&g);g};}\n");
    let mut seen = HashSet::new();
    let mut buffers = false;
    for (ordinal, &name) in names.iter().enumerate() {
        if !seen.insert(name)
            || name.starts_with("__")
            || name.starts_with("kyna_host_")
            || matches!(name, "memory" | "kyna_bytes_ptr" | "kyna_bytes_reserve")
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(format!("KWASM1001: invalid or duplicate export {name}"));
        }
        let linked = format!("__ky_module_0_{name}");
        let (id, f) = program
            .functions
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == name || f.name == linked)
            .ok_or_else(|| format!("KWASM1001: unknown function {name}"))?;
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
            write!(code, "a{i}:{},", scalar(ty)?).unwrap();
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
        let call = format!("f{id}::<false>(g,0{args})");
        let result = if matches!(f.result, Type::Bytes | Type::Text) {
            buffers = true;
            "u32"
        } else if f.result == Type::Void {
            "()"
        } else {
            scalar(f.result)?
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
    if buffers {
        code.push_str(include_str!("wasm/buffers.rs.in"));
    }
    Ok(code)
}

pub(crate) fn build_wasm(program: &Program, output: &Path, names: &[&str]) -> Result<(), String> {
    let mut generated = super::super::emit_target(program, true);
    let exports = wrappers(program, names)?;
    generated.append_runtime();
    generated.push_str(&exports);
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
        return Err(format!("KWASM1003: WebAssembly build failed (requires wasm32-unknown-unknown and rust-src for exceptions): {}",String::from_utf8_lossy(&result.stderr)));
    }
    let module = fs::read(&binary).map_err(|e| e.to_string())?;
    let renamed =
        exports::rename(&module, names).ok_or("KWASM1003: missing or malformed Wasm exports")?;
    fs::write(&binary, renamed).map_err(|e| e.to_string())?;
    fs::rename(binary, output).map_err(|e| e.to_string())
}
