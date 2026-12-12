//! Read a bounded public directory once. Request paths only index this snapshot.
use crate::server::{decode, Outgoing};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;

const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Default)]
pub struct StaticFiles {
    files: BTreeMap<String, Arc<[u8]>>,
    remaining: u64,
    entries: usize,
}

impl StaticFiles {
    pub fn load(prefix: &str, directory: &str) -> crate::Result<Self> {
        if !prefix.starts_with('/') || directory.is_empty() {
            return Err((
                "KHTTP1105",
                "mount needs an absolute URL path and a public directory".into(),
            ));
        }
        let mut assets = Self {
            remaining: MAX_BYTES,
            ..Default::default()
        };
        let root = Path::new(directory);
        if !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(("KHTTP1105", "expected a public directory".into()));
        }
        assets
            .visit(root, prefix.trim_end_matches('/'), 0)
            .map_err(|e| ("KHTTP1105", format!("cannot load public directory: {e}")))?;
        Ok(assets)
    }

    fn visit(&mut self, dir: &Path, prefix: &str, depth: usize) -> io::Result<()> {
        if depth > 32 {
            return Err(io::Error::other("more than 32 nested directories"));
        }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            self.entries += 1;
            if self.entries > 4096 {
                return Err(io::Error::other("more than 4096 entries"));
            }
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || name.contains('\\') {
                continue;
            }
            let key = format!("{prefix}/{name}");
            let kind = entry.file_type()?;
            if kind.is_dir() {
                self.visit(&entry.path(), &key, depth + 1)?;
            } else if kind.is_file() {
                let mut bytes = Vec::new();
                fs::File::open(entry.path())?
                    .take(self.remaining + 1)
                    .read_to_end(&mut bytes)?;
                self.remaining = self
                    .remaining
                    .checked_sub(bytes.len() as u64)
                    .ok_or_else(|| io::Error::other("public files exceed 32 MiB"))?;
                self.files.insert(key, bytes.into());
            }
        }
        Ok(())
    }

    pub fn lookup(&self, path: &str) -> Option<Outgoing> {
        let mut key = decode(path, false);
        if !self.files.contains_key(&key) {
            key = format!("{}/index.html", key.trim_end_matches('/'));
        }
        let bytes = self.files.get(&key)?;
        let mime = match key.rsplit('.').next()?.to_ascii_lowercase().as_str() {
            "html" | "htm" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" | "mjs" => "text/javascript; charset=utf-8",
            "json" => "application/json",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "wasm" => "application/wasm",
            "woff2" => "font/woff2",
            "txt" => "text/plain; charset=utf-8",
            _ => "application/octet-stream",
        };
        let mut reply = Outgoing::text(200, "");
        reply.binary = Some(bytes.clone());
        reply.headers.insert("content-type".into(), mime.into());
        reply
            .headers
            .insert("x-content-type-options".into(), "nosniff".into());
        Some(reply)
    }
}
