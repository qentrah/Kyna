use crate::scaffold::{flag, option};
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
    process::{Command, ExitCode},
};

pub fn run(args: &[OsString]) -> Result<ExitCode, String> {
    let mut options: Vec<_> = args
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    flag(&mut options, "--no-color");
    flag(&mut options, "--no-interactive");
    let prefix = option(&mut options, "--prefix")?
        .map(PathBuf::from)
        .or_else(|| env::var_os("KYNA_INSTALL_PREFIX").map(PathBuf::from))
        .or_else(|| {
            if cfg!(windows) {
                env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Kyna"))
            } else {
                env::var_os("HOME").map(|p| PathBuf::from(p).join(".local"))
            }
        })
        .ok_or("cannot determine installation prefix")?;
    let version = option(&mut options, "--version")?;
    let channel = option(&mut options, "--channel")?;
    let [action] = options.as_slice() else {
        return Err("expected self update or self uninstall".into());
    };
    if action == "uninstall" && version.is_none() && channel.is_none() {
        uninstall(&prefix)?;
    } else if action == "update" {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut command = if cfg!(windows) {
            let installer = temp.path().join("install.ps1");
            fs::write(&installer, include_bytes!("../../../install.ps1"))
                .map_err(|e| e.to_string())?;
            let mut command = Command::new("powershell");
            command
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(installer)
                .args(["-NonInteractive", "-Prefix"])
                .arg(prefix);
            if let Some(v) = version {
                command.arg("-Version").arg(v);
            }
            if let Some(v) = channel {
                command.arg("-Channel").arg(v);
            }
            command
        } else {
            let installer = temp.path().join("install.sh");
            fs::write(&installer, include_bytes!("../../../install.sh"))
                .map_err(|e| e.to_string())?;
            let mut command = Command::new("sh");
            command
                .arg(installer)
                .args(["--no-interactive", "--prefix"])
                .arg(prefix);
            if let Some(v) = version {
                command.arg("--version").arg(v);
            }
            if let Some(v) = channel {
                command.arg("--channel").arg(v);
            }
            command
        };
        let status = command.status().map_err(|e| e.to_string())?;
        if !status.success() {
            return Ok(ExitCode::from(2));
        }
    } else {
        return Err(
            "expected self update [--channel stable|preview] [--version VERSION] or self uninstall"
                .into(),
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn uninstall(prefix: &Path) -> Result<(), String> {
    let prefix = prefix.canonicalize().map_err(|e| e.to_string())?;
    let manifest = prefix.join("share/kyna/install-manifest.txt");
    if !manifest
        .canonicalize()
        .is_ok_and(|p| p.starts_with(&prefix))
    {
        return Err("installation manifest is missing or outside the selected prefix".into());
    }
    let text = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for line in text.lines() {
        let relative = Path::new(line);
        if line.is_empty()
            || !relative
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            || !["bin", "share/kyna", "include", "licenses", "lib"]
                .iter()
                .any(|dir| relative.starts_with(dir))
        {
            return Err("invalid install manifest path".into());
        }
        let path = prefix.join(relative);
        if path.exists() || path.is_symlink() {
            if !path
                .parent()
                .unwrap()
                .canonicalize()
                .map_err(|e| e.to_string())?
                .starts_with(&prefix)
                || path.is_dir()
            {
                return Err("invalid managed file in installation manifest".into());
            }
            files.push(path);
        }
    }
    files.push(manifest);
    remove_files(&files)
}

#[cfg(not(windows))]
fn remove_files(files: &[PathBuf]) -> Result<(), String> {
    for file in files {
        if let Err(e) = fs::remove_file(file) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("{}: {e}", file.display()));
            }
        }
    }
    Ok(())
}

#[cfg(windows)]
fn remove_files(files: &[PathBuf]) -> Result<(), String> {
    // Windows holds the executable open until this process exits. The helper
    // receives verified paths as JSON data and exits once its parent releases them.
    let temp = tempfile::Builder::new()
        .suffix(".json")
        .tempfile()
        .map_err(|e| e.to_string())?;
    serde_json::to_writer(temp.as_file(), files).map_err(|e| e.to_string())?;
    let (_, list) = temp.keep().map_err(|e| e.to_string())?;
    let status=Command::new("powershell").args(["-NoProfile","-NonInteractive","-Command",
        "$ErrorActionPreference='Stop'; Wait-Process -Id $env:KYNA_PARENT_PID -ErrorAction SilentlyContinue; try { Get-Content -Raw -Encoding UTF8 -LiteralPath $env:KYNA_FILE_LIST | ConvertFrom-Json | ForEach-Object { foreach ($path in $_) { if (Test-Path -LiteralPath $path) { Remove-Item -Force -LiteralPath $path } } } } finally { Remove-Item -LiteralPath $env:KYNA_FILE_LIST }"])
        .env("KYNA_PARENT_PID",std::process::id().to_string()).env("KYNA_FILE_LIST",&list)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    if let Err(error) = status {
        let _ = fs::remove_file(list);
        return Err(error.to_string());
    }
    Ok(())
}
