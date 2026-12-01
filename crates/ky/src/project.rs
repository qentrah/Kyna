use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn manifest(start: &Path) -> Result<Option<(PathBuf, toml::Table)>, String> {
    let start = fs::canonicalize(start).map_err(|e| format!("{}: {e}", start.display()))?;
    let Some(manifest) = start
        .ancestors()
        .map(|dir| dir.join("kyna.toml"))
        .find(|path| path.is_file())
    else {
        return Ok(None);
    };
    let text = fs::read_to_string(&manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("{}: {e}", manifest.display()))?;
    Ok(Some((manifest, table)))
}

pub fn server_options(
    start: &Path,
    host: Option<String>,
    port: Option<u16>,
) -> Result<Vec<(&'static str, String)>, String> {
    let Some((_, table)) = manifest(start)? else {
        return Ok(vec![]);
    };
    let server = table.get("server");
    let host = host.unwrap_or_else(|| {
        server
            .and_then(|s| s.get("host"))
            .and_then(|s| s.as_str())
            .unwrap_or("127.0.0.1")
            .to_owned()
    });
    let port = match port {
        Some(port) => port,
        None => server
            .and_then(|s| s.get("port"))
            .and_then(|v| v.as_integer())
            .unwrap_or(3000)
            .try_into()
            .ok()
            .filter(|&n| n != 0)
            .ok_or("kyna.toml server.port must be between 1 and 65535")?,
    };
    Ok(vec![
        ("KYNA_SERVER_HOST", host),
        ("KYNA_SERVER_PORT", port.to_string()),
    ])
}

pub fn entry(start: &Path) -> Result<PathBuf, String> {
    let (manifest, table) =
        manifest(start)?.ok_or("supply a source file or run inside a project with kyna.toml")?;
    let entry = table
        .get("project")
        .and_then(|v| v.get("entry"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{}: missing project.entry", manifest.display()))?;
    let root = manifest.parent().unwrap();
    let path = root.join(entry);
    let resolved = fs::canonicalize(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !resolved.starts_with(root) || !resolved.is_file() {
        return Err(format!(
            "{}: entry must be a file inside the project",
            path.display()
        ));
    }
    Ok(path)
}

pub fn overlays(path: &Path) -> Result<std::collections::HashMap<PathBuf, String>, String> {
    let read = || -> Result<std::collections::HashMap<PathBuf, String>, String> {
        if fs::metadata(path).map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
            return Err("source overlay exceeds size limit".into());
        }
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let table: toml::Table = text.parse::<toml::Table>().map_err(|e| e.to_string())?;
        let records = table
            .get("source")
            .and_then(|v| v.as_array())
            .ok_or("expected [[source]] records")?;
        let mut found = std::collections::HashMap::new();
        for record in records {
            let file = record
                .get("path")
                .and_then(|v| v.as_str())
                .map(Path::new)
                .filter(|p| p.is_absolute())
                .ok_or("overlay requires an absolute path")?;
            let content = record
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or("overlay requires source content")?;
            found.insert(kyna_sdk::modules::canonical(file), content.to_owned());
        }
        Ok(found)
    };
    read().map_err(|e| format!("{}: {e}", path.display()))
}

pub fn same_file(source: &Path, output: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(left), Ok(right)) = (source.metadata(), output.metadata()) {
            return left.dev() == right.dev() && left.ino() == right.ino();
        }
    }
    match (source.canonicalize(), output.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

pub fn replace(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut temp = tempfile::NamedTempFile::new_in(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    if let Ok(meta) = fs::metadata(path) {
        temp.as_file().set_permissions(meta.permissions())?;
    }
    temp.write_all(contents)?;
    temp.persist(path)?;
    Ok(())
}
