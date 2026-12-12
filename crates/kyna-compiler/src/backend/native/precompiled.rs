//! Reuse the Rust runtime across standalone builds.
use super::{BuildDir, Toolchain, OMIT_ERROR_HANDLERS, OPTIMIZED_CODEGEN};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

const FLAGS: &[&str] = &[
    "--edition=2021",
    "--crate-name",
    "kyna_precompiled_runtime",
    "--crate-type=rlib",
];

// A truncated rlib can still have a valid archive header. Verify all bytes
// before passing it to rustc, including on the lock-free cache hit path.
fn intact(path: &Path) -> bool {
    let Ok(expected) = fs::read(path.with_extension("sha256")) else {
        return false;
    };
    fs::read(path).is_ok_and(|bytes| Sha256::digest(bytes).as_slice() == expected)
}

// Explicit opt-in makes cache failures visible to benchmark and CI callers.
// In automatic mode an unavailable cache must not prevent a standalone build.
pub(super) fn select(tools: &Toolchain, handler_free: bool) -> Result<Option<PathBuf>, String> {
    match std::env::var_os("KYNA_PRECOMPILE_RUNTIME").as_deref() {
        None => Ok(library(tools, handler_free).ok()),
        Some(mode) if mode == "1" => library(tools, handler_free).map(Some),
        Some(_) => Ok(None),
    }
}

fn library(tools: &Toolchain, handler_free: bool) -> Result<PathBuf, String> {
    let handler_flags = if handler_free {
        OMIT_ERROR_HANDLERS
    } else {
        &[]
    };
    let input = kyna_runtime::RUNTIME_SOURCE;
    let mut digest = Sha256::new();
    digest.update(tools.rustc.as_os_str().as_encoded_bytes());
    digest.update([0]);
    digest.update(tools.identity()?);
    digest.update([0]);
    digest.update(
        std::env::var_os("MACOSX_DEPLOYMENT_TARGET")
            .unwrap_or_default()
            .as_encoded_bytes(),
    );
    digest.update([0]);
    if let Some(sdk) = &tools.sdk {
        digest.update(sdk.as_os_str().as_encoded_bytes());
    }
    digest.update([0]);
    digest.update(FLAGS.join("\0"));
    digest.update(OPTIMIZED_CODEGEN.join("\0"));
    digest.update(handler_flags.join("\0"));
    digest.update(input);
    let hash = digest.finalize();
    let mut key = String::with_capacity(hash.len() * 2);
    for byte in hash {
        write!(key, "{byte:02x}").unwrap();
    }
    let cache = crate::build_cache::target_dir()?
        .join("kyna-standalone-runtime")
        .join(key);
    let library = cache.join("libkyna_precompiled_runtime.rlib");
    if intact(&library) {
        return Ok(library);
    }
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(cache.join("build.lock"))
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    if !intact(&library) {
        let work = BuildDir::create(&cache).map_err(|e| e.to_string())?;
        let source = work.0.join("runtime.rs");
        let staged = work.0.join("libkyna_precompiled_runtime.rlib");
        fs::write(&source, input).map_err(|e| e.to_string())?;
        let output = tools
            .command()
            .args(FLAGS)
            .args(OPTIMIZED_CODEGEN)
            .args(handler_flags)
            .arg("-o")
            .arg(&staged)
            .arg("--")
            .arg(&source)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "cannot precompile Kyna runtime: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let digest = Sha256::digest(fs::read(&staged).map_err(|e| e.to_string())?);
        let checksum = staged.with_extension("sha256");
        fs::write(&checksum, digest).map_err(|e| e.to_string())?;
        fs::rename(staged, &library).map_err(|e| e.to_string())?;
        fs::rename(checksum, library.with_extension("sha256")).map_err(|e| e.to_string())?;
    }
    Ok(library)
}
