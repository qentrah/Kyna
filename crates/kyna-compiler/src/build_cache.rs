//! Native build artifacts must stay in the configured or per-user cache.
// Keep the original Cargo target path so existing builds remain reusable.
use std::path::PathBuf;

pub(crate) fn target_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR").filter(|dir| !dir.is_empty()) {
        return std::path::absolute(dir).map_err(|e| e.to_string());
    }
    let directory = |key| {
        std::env::var_os(key)
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
    };
    let base = directory("XDG_CACHE_HOME")
        .or_else(|| directory("LOCALAPPDATA"))
        .or_else(|| directory("HOME").map(|home| home.join(".cache")))
        .ok_or("no user cache directory available")?;
    Ok(base.join("kyna/native-gui"))
}
