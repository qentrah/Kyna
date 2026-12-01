//! Cache successful name-resolution edits under a versioned host-owned directory.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

const VERSION: &str = concat!("KYC-rust-link-3-", env!("CARGO_PKG_VERSION"));

#[derive(Serialize, Deserialize)]
pub(super) struct Edit {
    pub at: usize,
    pub next: usize,
    pub spelling: Option<String>,
}

fn directory() -> Option<PathBuf> {
    if env::var_os("KYNA_DISABLE_EXPORT_CACHE").is_some_and(|value| !value.is_empty()) {
        return None;
    }
    let dir = if let Some(path) = env::var_os("KYNA_EXPORT_CACHE_DIR") {
        PathBuf::from(path)
    } else if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Kyna/Cache/exports")
    } else if cfg!(target_os = "macos") {
        PathBuf::from(env::var_os("HOME")?).join("Library/Caches/Kyna/exports")
    } else {
        env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))?
            .join("kyna/exports")
    };
    dir.is_absolute().then_some(dir)
}

pub(super) fn module_key(module: &Path) -> u128 {
    let digest = Sha256::digest(module.as_os_str().as_encoded_bytes());
    u128::from_le_bytes(digest[..16].try_into().unwrap())
}
pub(super) fn cache_path(module: &Path) -> Option<PathBuf> {
    let key = module_key(module);
    Some(directory()?.join(format!(
        "{}.{key:032x}.kyc",
        module.file_name()?.to_string_lossy()
    )))
}

pub(super) fn fingerprint(
    module: &Path,
    source: &str,
    dependencies: impl Iterator<Item = [u8; 32]>,
) -> [u8; 32] {
    let mut h = Sha256::new();
    let path = module.as_os_str().as_encoded_bytes();
    h.update(path.len().to_le_bytes());
    h.update(path);
    h.update(source.len().to_le_bytes());
    h.update(source);
    for stamp in dependencies {
        h.update(stamp)
    }
    h.finalize().into()
}

#[derive(Serialize, Deserialize)]
struct Record {
    stamp: [u8; 32],
    edits: Vec<Edit>,
}

pub(super) fn read(path: &Path, stamp: [u8; 32], tokens: usize) -> Option<Vec<Edit>> {
    let file = fs::read_to_string(path).ok()?;
    let (header, body) = file.split_once('\n')?;
    if header != VERSION {
        return None;
    }
    let record: Record = serde_json::from_str(body).ok()?;
    if record.stamp != stamp {
        return None;
    }
    let mut previous = 0;
    for edit in &record.edits {
        if edit.at < previous || edit.at >= edit.next || edit.next > tokens {
            return None;
        }
        previous = edit.next;
    }
    Some(record.edits)
}

pub(super) struct Pending {
    path: PathBuf,
    record: Record,
}
impl Pending {
    pub fn new(path: PathBuf, stamp: [u8; 32], edits: Vec<Edit>) -> Self {
        Self {
            path,
            record: Record { stamp, edits },
        }
    }
    pub fn publish(&self) -> std::io::Result<()> {
        let parent = self.path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        writeln!(file, "{VERSION}")?;
        serde_json::to_writer(&mut file, &self.record)?;
        file.persist(&self.path)?;
        Ok(())
    }
}
