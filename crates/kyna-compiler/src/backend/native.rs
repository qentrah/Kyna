//! Invokes the host toolchain and publishes native artifacts.
use super::{emit, Program};

mod precompiled;
mod toolchain;
pub(crate) mod wasm;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use toolchain::Toolchain;

// Each standalone build supplies a single generated source. Avoid the default
// local ThinLTO pass and bitcode output to keep fresh builds responsive.
const OPTIMIZED_CODEGEN: &[&str] = &[
    "-C",
    "opt-level=2",
    "-C",
    "lto=off",
    "-C",
    "embed-bitcode=no",
];

fn rustc(tools: &Toolchain) -> Command {
    let mut command = tools.command();
    command
        .args(["--edition=2021", "--crate-name", "kyna_app"])
        .args(OPTIMIZED_CODEGEN);
    command
}

const OMIT_ERROR_HANDLERS: &[&str] = &["--cfg=kyna_omit_error_handlers", "-C", "panic=abort"];

fn omit_error_handlers(compiler: &mut Command) {
    // This configuration reports Kyna errors and exits directly. No generated
    // code can catch Rust's unwind marker in this mode.
    compiler.args(OMIT_ERROR_HANDLERS);
}

// Build beside the final output, so atomic publication works across mount points.
struct BuildDir(PathBuf);

impl BuildDir {
    fn create(parent: &Path) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".ky-build-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            }
        }
    }
}

impl Drop for BuildDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn build(
    program: &Program,
    output: &Path,
    mut phase: impl FnMut(&str),
) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = BuildDir::create(parent).map_err(|err| {
        format!(
            "cannot create build directory in {}: {err}",
            parent.display()
        )
    })?;
    let source = work.0.join("program.rs");
    let binary = work
        .0
        .join(format!("program{}", std::env::consts::EXE_SUFFIX));
    phase("staging");
    let mut generated = emit(program);
    phase("emission");
    if generated.gui || generated.science || generated.services {
        generated.append_runtime();
        crate::gui_project::build(
            &work.0,
            &generated.code,
            &binary,
            generated.gui,
            generated.science,
            generated.services,
        )?;
        return fs::rename(binary, output)
            .map_err(|err| format!("cannot publish {}: {err}", output.display()));
    }
    let tools = Toolchain::resolve();
    let mut compiler = rustc(&tools);
    let handler_free = !generated.uses_error_handlers;
    if handler_free {
        omit_error_handlers(&mut compiler);
    }
    phase("toolchain");
    if let Some(library) = precompiled::select(&tools, handler_free)? {
        let mut dependency = std::ffi::OsString::from("kyna_precompiled_runtime=");
        dependency.push(library);
        compiler.arg("--extern").arg(dependency);
        generated
            .code
            .push_str("extern crate kyna_precompiled_runtime as rt;\n");
    } else {
        generated.append_runtime();
    }
    phase("runtime");
    fs::write(&source, generated.code)
        .map_err(|err| format!("cannot write generated code: {err}"))?;
    phase("write_source");
    let result = compiler
        .arg("-o")
        .arg(&binary)
        .arg("--")
        .arg(&source)
        .output()
        .map_err(|err| format!("cannot start rustc for the native build: {err}"))?;
    phase("rustc_including_link");
    if !result.status.success() {
        return Err(format!(
            "native compilation failed ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    fs::rename(binary, output).map_err(|err| format!("cannot publish {}: {err}", output.display()))
}

pub(crate) fn export_gui(program: &Program, directory: &Path) -> Result<(), String> {
    let mut generated = emit(program);
    if !generated.gui {
        return Err("GUI project export requires a GUI application".into());
    }
    if directory.exists()
        && directory
            .read_dir()
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err("GUI export directory must be empty".into());
    }
    generated.append_runtime();
    crate::gui_project::write(
        directory,
        &generated.code,
        generated.gui,
        generated.science,
        generated.services,
    )
    .map_err(|e| e.to_string())
}

pub(crate) fn mir(program: &Program) -> Result<String, String> {
    let mut generated = emit(program);
    let work = BuildDir::create(&std::env::temp_dir()).map_err(|e| e.to_string())?;
    let listing = work.0.join("program.mir");
    let emit_arg = format!("--emit=mir={}", listing.display());
    generated.append_runtime();
    let output = if generated.gui || generated.science || generated.services {
        let target = crate::build_cache::target_dir()?;
        let cache = target.join("kyna-mir");
        let _lock = crate::gui_project::lock_target(&cache)?;
        let project = BuildDir::create(&cache).map_err(|e| e.to_string())?;
        crate::gui_project::write_project(
            &project.0,
            &generated.code,
            generated.gui,
            generated.science,
            generated.services,
            crate::gui_project::Dependencies::SharedParent,
        )
        .map_err(|e| e.to_string())?;
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        Command::new(cargo)
            .current_dir(&project.0)
            .args([
                "rustc",
                "--locked",
                "--release",
                "--bin",
                "kyna_app",
                "--jobs",
                "2",
                "--target-dir",
            ])
            .arg(target)
            .arg("--")
            .arg(emit_arg)
            .output()
    } else {
        let source = work.0.join("program.rs");
        fs::write(&source, generated.code).map_err(|e| e.to_string())?;
        let tools = Toolchain::resolve();
        let mut compiler = rustc(&tools);
        compiler.arg(emit_arg).arg("--").arg(source).output()
    }
    .map_err(|e| format!("cannot start MIR compiler: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "MIR inspection failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    fs::read_to_string(listing).map_err(|e| e.to_string())
}
