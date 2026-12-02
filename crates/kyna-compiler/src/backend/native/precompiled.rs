//! Reuse the standalone Rust runtime on builds that explicitly opt in.
use super::{toolchain, BuildDir, OMIT_ERROR_HANDLERS, OPTIMIZED_CODEGEN};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const FLAGS: &[&str] = &[
    "--edition=2021",
    "--crate-name",
    "kyna_precompiled_runtime",
    "--crate-type=rlib",
];

// Rust rlibs are archives. A missing archive header indicates a partial
// or damaged entry and can be repaired under the normal cache lock.
fn has_archive_header(path: &Path) -> bool {
    let mut header = [0; 9];
    fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .is_ok()
        && header.starts_with(b"!<arch>\n")
}

pub(super) fn library(handler_free: bool) -> Result<PathBuf, String> {
    let handler_flags = if handler_free {
        OMIT_ERROR_HANDLERS
    } else {
        &[]
    };
    let mut compiler = toolchain();
    let rustc = compiler.arg("-vV").output().map_err(|e| e.to_string())?;
    if !rustc.status.success() {
        return Err(format!(
            "cannot identify Rust toolchain: {}",
            String::from_utf8_lossy(&rustc.stderr)
        ));
    }
    let input = kyna_runtime::RUNTIME_SOURCE;
    let mut digest = Sha256::new();
    digest.update(compiler.get_program().as_encoded_bytes());
    digest.update([0]);
    digest.update(&rustc.stdout);
    for var in ["MACOSX_DEPLOYMENT_TARGET", "SDKROOT"] {
        digest.update(std::env::var_os(var).unwrap_or_default().as_encoded_bytes());
        digest.update([0]);
    }
    digest.update(FLAGS.join("\0"));
    digest.update(OPTIMIZED_CODEGEN.join("\0"));
    digest.update(handler_flags.join("\0"));
    digest.update(input);
    let hash = digest.finalize();
    let mut key = String::with_capacity(hash.len() * 2);
    for byte in hash {
        write!(key, "{byte:02x}").unwrap();
    }
    let cache = crate::gui_project::cache_dir()?
        .join("kyna-standalone-runtime")
        .join(key);
    let library = cache.join("libkyna_precompiled_runtime.rlib");
    if has_archive_header(&library) {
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
    if !has_archive_header(&library) {
        let work = BuildDir::create(&cache).map_err(|e| e.to_string())?;
        let source = work.0.join("runtime.rs");
        let staged = work.0.join("libkyna_precompiled_runtime.rlib");
        fs::write(&source, input).map_err(|e| e.to_string())?;
        let output = toolchain()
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
        fs::rename(staged, &library).map_err(|e| e.to_string())?;
    }
    Ok(library)
}
