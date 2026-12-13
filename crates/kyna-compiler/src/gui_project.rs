//! Materializes and builds the generated Cargo application and its bundled GUI backend.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

include!(concat!(env!("OUT_DIR"), "/gui_files.rs"));

fn write_if_changed(path: PathBuf, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let contents = contents.as_ref();
    if fs::read(&path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    fs::write(path, contents)
}

pub(crate) fn write(
    project: &Path,
    code: &str,
    gui: bool,
    science: bool,
    services: bool,
) -> io::Result<()> {
    write_project(project, code, gui, science, services, Dependencies::Local)
}

pub(crate) enum Dependencies {
    Local,
    SharedParent,
}

/// Inspection directories are private children of a locked cache directory.
/// Only bundled source files are shared across those inspections.
pub(crate) fn write_project(
    project: &Path,
    code: &str,
    gui: bool,
    science: bool,
    services: bool,
    dependencies: Dependencies,
) -> io::Result<()> {
    let prefix = match dependencies {
        Dependencies::Local => "",
        Dependencies::SharedParent => "../",
    };
    fs::create_dir_all(project.join("src"))?;
    write_if_changed(project.join("src/main.rs"), code)?;
    let mut manifest=String::from("[package]\nname = \"kyna-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[[bin]]\nname = \"kyna_app\"\npath = \"src/main.rs\"\n\n[workspace]\n\n[dependencies]\n");
    let mut features = Vec::new();
    for (enabled, name, files) in [
        (gui, "kyna-gui", GUI_FILES),
        (science, "kyna-science", SCIENCE_FILES),
        (services, "kyna-services", SERVICES_FILES),
    ] {
        if enabled {
            features.push(format!("\"dep:{name}\""));
        }
        manifest.push_str(&format!(
            "{name} = {{ path = \"{prefix}{name}\", optional = true }}\n"
        ));
        for (relative, bytes) in files {
            let dst = project.join(prefix).join(name).join(relative);
            fs::create_dir_all(dst.parent().unwrap())?;
            write_if_changed(dst, bytes)?;
        }
    }
    manifest.push_str(&format!(
        "\n[features]\ndefault = [{}]\n",
        features.join(",")
    ));
    let lock = include_bytes!("../templates/native-app.lock");
    if gui {
        manifest.push_str(
            r#"
[lib]
name = "kyna_app"
crate-type = ["cdylib"]
path = "src/android.rs"

[package.metadata.android]
package = "org.kyna.application"
build_targets = ["aarch64-linux-android"]

[package.metadata.android.sdk]
min_sdk_version = 28
target_sdk_version = 35
"#,
        );
        fs::write(
            project.join("src/android.rs"),
            r#"#![cfg(target_os="android")]
include!("main.rs");
#[no_mangle]
fn android_main(app:kyna_gui::AndroidApp) { kyna_gui::android_entry(app,main); }
"#,
        )?;
    }
    write_if_changed(project.join("Cargo.toml"), manifest)?;
    write_if_changed(project.join("Cargo.lock"), lock)
}

pub(crate) fn lock_target(target: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(target).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(target.join(".kyna-build.lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    Ok(lock)
}

pub(crate) fn build(
    project: &Path,
    code: &str,
    destination: &Path,
    gui: bool,
    science: bool,
    services: bool,
) -> Result<(), String> {
    let name = project
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid build directory")?;
    let staging = format!("native{name}{}", std::env::consts::EXE_SUFFIX);
    let target = crate::build_cache::target_dir()?;
    // Older compilers and raw Cargo commands may also use this cache.
    let _lock = lock_target(&target)?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    if services && !gui && !science {
        // A stable source path lets Cargo reuse both the services crate and the
        // linked application. Hold the target lock until our private copy exists.
        // Older compilers build different path dependencies with the same
        // Cargo package identities. Keep their artifacts out of this target.
        let server = target.join("kyna-server-project");
        write(&server, code, false, false, true).map_err(|e| e.to_string())?;
        // Match standalone optimization for the generated application only.
        // Keep Cargo's local ThinLTO for calls into the embedded runtime and
        // leave the release profile of the cached dependencies unchanged.
        let mut command = Command::new(cargo);
        command
            .current_dir(&server)
            .args([
                "rustc",
                "--release",
                "--locked",
                "--bin",
                "kyna_app",
                "--message-format=json-render-diagnostics",
                "--target-dir",
            ])
            .arg(server.join("target"))
            .args(["--", "-C", "opt-level=2"]);
        // Cargo runs rustc from the package root. Keep a single cache under
        // the locked server target, scoped to the generated binary only.
        if std::env::var_os("KYNA_INCREMENTAL").is_some_and(|mode| mode == "1") {
            command.args(["-C", "incremental=target/kyna-incremental"]);
        }
        let output = command
            .output()
            .map_err(|e| format!("cannot start Cargo for native build: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "native Cargo build failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let executable = String::from_utf8_lossy(&output.stdout)
            .lines()
            .rev()
            .find_map(|line| {
                let artifact: serde_json::Value = serde_json::from_str(line).ok()?;
                if artifact["reason"] != "compiler-artifact"
                    || artifact["target"]["name"] != "kyna_app"
                {
                    return None;
                }
                artifact["executable"].as_str().map(PathBuf::from)
            })
            .ok_or("Cargo did not report the server executable")?;
        fs::copy(executable, destination)
            .map_err(|e| format!("cannot stage server executable: {e}"))?;
        return Ok(());
    }
    write(project, code, gui, science, services)
        .map_err(|e| format!("cannot write native project: {e}"))?;
    let output = Command::new(cargo)
        .current_dir(project)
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
        .arg(&target)
        .arg("--")
        .arg(format!("--emit=link={staging}"))
        .output()
        .map_err(|e| format!("cannot start Cargo for native build: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "native Cargo build failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    fs::rename(project.join(staging), destination)
        .map_err(|e| format!("cannot stage native executable: {e}"))?;
    Ok(())
}
