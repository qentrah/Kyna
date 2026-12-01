//! Invokes the host toolchain and publishes native artifacts.
use super::{emit, Program};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn rustc() -> Command {
    let executable = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut command = Command::new(executable);
    command.args([
        "--edition=2021",
        "--crate-name",
        "kyna_app",
        "-C",
        "opt-level=2",
    ]);
    command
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

pub(crate) fn build(program: &Program, output: &Path) -> Result<(), String> {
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
    let generated = emit(program);
    if generated.gui || generated.science || generated.services {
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
    fs::write(&source, generated.code)
        .map_err(|err| format!("cannot write generated code: {err}"))?;
    let result = rustc()
        .arg("-o")
        .arg(&binary)
        .arg("--")
        .arg(&source)
        .output()
        .map_err(|err| format!("cannot start rustc for the native build: {err}"))?;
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
    let generated = emit(program);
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
    let generated = emit(program);
    let work = BuildDir::create(&std::env::temp_dir()).map_err(|e| e.to_string())?;
    let listing = work.0.join("program.mir");
    let emit_arg = format!("--emit=mir={}", listing.display());
    let output = if generated.gui || generated.science || generated.services {
        crate::gui_project::write(
            &work.0,
            &generated.code,
            generated.gui,
            generated.science,
            generated.services,
        )
        .map_err(|e| e.to_string())?;
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        Command::new(cargo)
            .current_dir(&work.0)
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
            .arg(crate::gui_project::cache_dir()?)
            .arg("--")
            .arg(emit_arg)
            .output()
    } else {
        let source = work.0.join("program.rs");
        fs::write(&source, generated.code).map_err(|e| e.to_string())?;
        rustc().arg(emit_arg).arg("--").arg(source).output()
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
