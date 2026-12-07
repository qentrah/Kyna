use super::{canonical, issue, ModuleOptions, ModuleReport};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub(super) fn declaration(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    [".t.ky", ".kyna.d", ".d.ky", ".ky.d"]
        .iter()
        .any(|ext| name.ends_with(ext))
}

fn member(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    !name.ends_with("_test.ky")
        && !name.ends_with("_test.kyna")
        && (declaration(path) || name.ends_with(".kyna") || name.ends_with(".ky"))
}

pub(super) struct Part {
    pub path: PathBuf,
    pub(super) start: usize,
    skipped_lines: usize,
}
pub(super) struct Package {
    pub parts: Vec<Part>,
}
impl Package {
    pub fn read(path: &Path, options: &ModuleOptions) -> Result<(Self, String), ModuleReport> {
        let error = |msg: String| issue(path, crate::tokenize("")[0], "K4000", msg);
        let mut files = BTreeSet::new();
        for entry in fs::read_dir(path).map_err(|e| error(e.to_string()))? {
            let file = entry.map_err(|e| error(e.to_string()))?.path();
            if member(&file) && file.is_file() {
                files.insert(file);
            }
        }
        for overlay in options.overlays.keys() {
            if overlay.parent() == Some(path) && member(overlay) {
                files.insert(overlay.clone());
            }
        }
        if files.is_empty() {
            return Err(error(
                "package directory contains no Kyna source files".into(),
            ));
        }
        let mut code = String::new();
        let mut parts = Vec::new();
        let mut lines = 0;
        for file in files {
            let file = canonical(&file);
            let source = match options.overlays.get(&file) {
                Some(text) => text.clone(),
                None => fs::read_to_string(&file)
                    .map_err(|e| error(format!("{}: {e}", file.display())))?,
            };
            parts.push(Part {
                path: file,
                start: code.len(),
                skipped_lines: lines,
            });
            code.push_str(&source);
            code.push('\n');
            lines += 1 + source.bytes().filter(|&b| b == b'\n').count();
        }
        Ok((Self { parts }, code))
    }
    pub fn sources<'a>(&'a self, code: &'a str) -> impl Iterator<Item = (&'a Path, &'a str)> {
        self.parts.iter().enumerate().map(move |(i, part)| {
            let end = self.parts.get(i + 1).map_or(code.len(), |next| next.start);
            (part.path.as_path(), &code[part.start..end])
        })
    }
    pub fn at(&self, offset: usize) -> &Part {
        &self.parts[self
            .parts
            .partition_point(|p| p.start <= offset)
            .saturating_sub(1)]
    }
    pub fn remap_location(&self, location: &mut kyna_compiler::SourceLocation) {
        let part = self.at(location.start);
        location.file = part.path.to_string_lossy().into_owned();
        location.start -= part.start;
        location.end -= part.start;
        location.line -= part.skipped_lines;
    }

    pub fn remap(&self, mut error: ModuleReport) -> ModuleReport {
        let part = self.at(error.diagnostic.start);
        error.file = part.path.clone();
        error.diagnostic.start -= part.start;
        error.diagnostic.end = error.diagnostic.end.saturating_sub(part.start);
        error.diagnostic.line = error
            .diagnostic
            .line
            .saturating_sub(part.skipped_lines)
            .max(1);
        error.end_line = error.end_line.saturating_sub(part.skipped_lines).max(1);
        error
    }
}
