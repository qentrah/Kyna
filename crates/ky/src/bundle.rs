//! Stage a native application and its declared assets, then publish the complete directory.
use kyna_sdk::modules::ModuleProgram;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

pub struct Error(pub &'static str, pub String);
type Result<T> = std::result::Result<T, Error>;
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self("KBUILD1003", e.to_string())
    }
}
fn asset_error(msg: impl Into<String>) -> Error {
    Error("KBUILD1002", msg.into())
}

fn assets(manifest: &toml::Table, root: &Path) -> Result<Vec<(PathBuf, PathBuf)>> {
    let Some(items) = manifest.get("build").and_then(|b| b.get("assets")) else {
        return Ok(Vec::new());
    };
    let items = items
        .as_array()
        .ok_or_else(|| asset_error("build.assets must be an array of file paths"))?;
    let mut assets = Vec::new();
    for value in items {
        let relative = Path::new(
            value
                .as_str()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| asset_error("each asset must name a file inside the project"))?,
        );
        if relative
            .components()
            .any(|c| !matches!(c, Component::CurDir | Component::Normal(_)))
        {
            return Err(asset_error(format!(
                "application asset must stay inside the project: {}",
                relative.display()
            )));
        }
        let source = root
            .join(relative)
            .canonicalize()
            .ok()
            .filter(|p| p.starts_with(root) && p.is_file())
            .ok_or_else(|| {
                asset_error(format!(
                    "application asset is missing or outside the project: {}",
                    relative.display()
                ))
            })?;
        assets.push((source, relative.to_owned()));
    }
    Ok(assets)
}

pub fn build(entry: &Path, program: &ModuleProgram, destination: &Path) -> Result<()> {
    let (manifest, table) = crate::project::manifest(entry)
        .map_err(|e| Error("KBUILD1001", e))?
        .ok_or_else(|| {
            Error(
                "KBUILD1001",
                "a native application bundle requires kyna.toml".into(),
            )
        })?;
    let root = manifest.parent().unwrap();
    let assets = assets(&table, root)?;
    if destination.symlink_metadata().is_ok() {
        return Err(Error(
            "KBUILD1003",
            format!("bundle output already exists: {}", destination.display()),
        ));
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let staging = tempfile::Builder::new()
        .prefix(".kyna-bundle-")
        .tempdir_in(parent)?;
    let app = staging.path().join("app");
    let bin = staging.path().join("bin");
    fs::create_dir(&app)?;
    fs::create_dir(&bin)?;
    let binary = bin.join(format!("application{}", std::env::consts::EXE_SUFFIX));
    program.build(&binary).map_err(|e| Error("KBUILD1003", e))?;
    for (source, name) in assets {
        let target = app.join(name);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::copy(source, target)?;
    }
    let launcher = staging.path().join("run");
    fs::write(&launcher,"#!/bin/sh\nset -eu\ncd -- \"$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)/app\"\nexec ../bin/application \"$@\"\n")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))?;
    }
    fs::write(
        staging.path().join("run.cmd"),
        "@echo off\r\ncd /d \"%~dp0app\"\r\n\"%~dp0bin\\application.exe\" %*\r\n",
    )?;
    let mut files = Vec::new();
    fn list(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                list(&entry.path(), files)?
            } else {
                files.push(entry.path())
            }
        }
        Ok(())
    }
    list(staging.path(), &mut files)?;
    files.sort();
    let mut sums = fs::File::create(staging.path().join("SHA256SUMS"))?;
    for file in files {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        let mut input = fs::File::open(&file)?;
        let mut buffer = [0u8; 16 * 1024];
        loop {
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        for byte in hash.finalize() {
            write!(sums, "{byte:02x}")?
        }
        writeln!(
            sums,
            "  {}",
            file.strip_prefix(staging.path())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        )?;
    }
    drop(sums);
    fs::rename(staging.path(), destination)?;
    Ok(())
}
