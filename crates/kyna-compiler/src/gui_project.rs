//! Materializes and builds the generated Cargo application and its bundled GUI backend.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

include!(concat!(env!("OUT_DIR"), "/gui_files.rs"));

pub(crate) fn write(
    project: &Path,
    code: &str,
    gui: bool,
    science: bool,
    services: bool,
) -> io::Result<()> {
    fs::create_dir_all(project.join("src"))?;
    fs::write(project.join("src/main.rs"), code)?;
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
            "{name} = {{ path = \"{name}\", optional = true }}\n"
        ));
        for (relative, bytes) in files {
            let dst = project.join(name).join(relative);
            fs::create_dir_all(dst.parent().unwrap())?;
            fs::write(dst, bytes)?;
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
    fs::write(project.join("Cargo.toml"), manifest)?;
    fs::write(project.join("Cargo.lock"), lock)
}

pub(crate) fn cache_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return std::path::absolute(dir).map_err(|e| e.to_string());
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    Ok(base.join("kyna/native-gui"))
}

pub(crate) fn build(
    project: &Path,
    code: &str,
    destination: &Path,
    gui: bool,
    science: bool,
    services: bool,
) -> Result<(), String> {
    write(project, code, gui, science, services)
        .map_err(|e| format!("cannot write native project: {e}"))?;
    // rustc writes directly into this invocation's build directory. A shared
    // Cargo target caches dependencies but never selects the executable to publish.
    let name = project
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid build directory")?;
    let staging = format!("native{name}{}", std::env::consts::EXE_SUFFIX);
    let target = cache_dir()?;
    // Older compilers and raw Cargo commands may also use this cache.
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(target.join(".kyna-build.lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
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
