use crate::{project, scaffold};
use std::{
    collections::HashMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
use toml_edit::{DocumentMut, InlineTable, Item, Table, Value};

type Result<T> = std::result::Result<T, String>;

pub fn dispatch(args: &[OsString]) -> Option<ExitCode> {
    let command = args.first()?.to_str()?;
    if !matches!(command, "install" | "add" | "remove") {
        return None;
    }
    let mut args: Vec<_> = args[1..]
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let quiet = scaffold::flag(&mut args, "--quiet");
    scaffold::flag(&mut args, "--no-color");
    scaffold::flag(&mut args, "--no-interactive");
    let json = scaffold::flag(&mut args, "--json");
    Some(
        match scaffold::root().and_then(|root| resolve(&root, command, args)) {
            Ok(()) => {
                if !quiet {
                    println!("Dependencies resolved");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                if json {
                    eprintln!(
                        "{}",
                        serde_json::json!({"diagnostics":[{"code":"KPROJECT1001","message":e}]})
                    );
                } else {
                    eprintln!("ky {command}: {e}");
                }
                ExitCode::from(2)
            }
        },
    )
}

fn git(cwd: &Path, args: &[&str]) -> Result<String> {
    let result = Command::new("git")
        .current_dir(cwd)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if result.status.success() {
        Ok(String::from_utf8_lossy(&result.stdout).trim().into())
    } else {
        Err(String::from_utf8_lossy(&result.stderr).trim().into())
    }
}

fn pin(root: &Path, name: &str, url: &str, revision: &str, frozen: bool) -> Result<String> {
    if url.starts_with('-') || revision.starts_with('-') || revision.is_empty() {
        return Err("invalid Git source or revision".into());
    }
    let base = root.join(".kyna/git").join(name);
    let objects = base.join("objects.git");
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    if !objects.exists() {
        git(&base, &["init", "--quiet", "--bare", "objects.git"])?;
    }
    let cached = if frozen {
        git(
            &objects,
            &["rev-parse", "--verify", &format!("{revision}^{{commit}}")],
        )
        .ok()
    } else {
        None
    };
    let commit = match cached {
        Some(id) => id,
        None => {
            // Resolve local Git URLs against the project directory.
            let local = root.join(url);
            let source = if local.exists() {
                local.to_string_lossy().into_owned()
            } else {
                url.to_owned()
            };
            git(
                &objects,
                &["fetch", "--quiet", "--no-tags", "--", &source, revision],
            )?;
            git(&objects, &["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?
        }
    };
    if !commit.bytes().all(|c| c.is_ascii_hexdigit()) || !matches!(commit.len(), 40 | 64) {
        return Err("git returned an invalid revision".into());
    }
    let checkout = base.join(&commit);
    if !checkout.is_dir() {
        let path = checkout.to_str().ok_or("invalid Git checkout path")?;
        // A deleted checkout may still be registered in the bare repository.
        git(
            &objects,
            &[
                "worktree", "add", "--quiet", "--force", "--detach", path, &commit,
            ],
        )?;
    }
    Ok(commit)
}

fn quote(value: &str) -> String {
    Value::from(value).to_string()
}

pub(super) fn install(root: &Path) -> Result<()> {
    resolve(root, "install", Vec::new())
}
fn resolve(root: &Path, command: &str, mut args: Vec<String>) -> Result<()> {
    let state = root.join(".kyna");
    fs::create_dir_all(&state).map_err(|e| e.to_string())?;
    let guard = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(state.join("install.guard"))
        .map_err(|e| e.to_string())?;
    guard.lock().map_err(|e| e.to_string())?;
    let manifest = root.join("kyna.toml");
    let before = fs::read_to_string(&manifest).map_err(|e| e.to_string())?;
    let mut doc = before.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    let locked = scaffold::flag(&mut args, "--locked");
    if locked && command != "install" {
        return Err("--locked is supported on install".into());
    }
    if doc.contains_key("native") {
        return Err("native package manifests require migration to Rust packages".into());
    }
    let deps = doc
        .entry("dependencies")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or("dependencies must be a table")?;
    if command == "add" || command == "remove" {
        let path = scaffold::option(&mut args, "--path")?;
        let url = scaffold::option(&mut args, "--git")?;
        let rev = scaffold::option(&mut args, "--rev")?;
        let [name] = args.as_slice() else {
            return Err("expected one dependency name".into());
        };
        if !scaffold::simple(name) {
            return Err("invalid dependency name".into());
        }
        if command == "remove" {
            if path.is_some() || url.is_some() || rev.is_some() {
                return Err("remove accepts a dependency name".into());
            }
            if deps.remove(name).is_none() {
                return Err(format!("dependency '{name}' does not exist"));
            }
        } else {
            let mut dep = InlineTable::new();
            match (path, url, rev) {
                (Some(p), None, None) => {
                    dep.insert("path", p.into());
                }
                (None, Some(u), r) => {
                    dep.insert("git", u.into());
                    if let Some(r) = r {
                        dep.insert("rev", r.into());
                    }
                }
                _ => return Err("supply --path DIRECTORY or --git URL [--rev REVISION]".into()),
            }
            deps.insert(name, Item::Value(Value::InlineTable(dep)));
        }
    } else if !args.is_empty() {
        return Err("unexpected argument".into());
    }
    let lockfile = root.join("kyna.lock");
    let previous = match fs::read_to_string(&lockfile) {
        Ok(s) => Some(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    let mut rows: Vec<_> = deps.iter().collect();
    rows.sort_by_key(|r| r.0);
    let mut lock = String::from("# Generated by ky. Do not edit.\nversion = 1\n\n");
    let old = previous
        .as_deref()
        .unwrap_or("")
        .parse::<toml::Table>()
        .map_err(|e| e.to_string())?;
    for (name, node) in rows {
        if !scaffold::simple(name) {
            return Err(format!("invalid dependency name '{name}'"));
        }
        let get = |k: &str| node.get(k).and_then(Item::as_str);
        lock += &format!("[[package]]\nname = {}\n", quote(name));
        match (get("path"), get("git")) {
            (Some(path), None) => {
                let dir = root
                    .join(path)
                    .canonicalize()
                    .map_err(|e| format!("{name}: {e}"))?;
                if !dir.is_dir() {
                    return Err(format!("{name}: expected dependency directory"));
                }
                let source = dir.to_string_lossy().replace('\\', "/");
                lock += &format!(
                    "source = {}\nchecksum = \"local\"\n\n",
                    quote(&format!("path+{source}"))
                );
            }
            (None, Some(url)) => {
                let mut rev = get("rev").unwrap_or("HEAD").to_owned();
                if locked {
                    let pkg = old
                        .get("package")
                        .and_then(|v| v.as_array())
                        .and_then(|rows| {
                            rows.iter()
                                .find(|r| r.get("name").and_then(|v| v.as_str()) == Some(name))
                        })
                        .ok_or("manifest and lock disagree")?;
                    if pkg.get("source").and_then(|v| v.as_str())
                        != Some(format!("git+{url}").as_str())
                    {
                        return Err("manifest and lock disagree".into());
                    }
                    if pkg
                        .get("requested")
                        .and_then(|v| v.as_str())
                        .is_some_and(|r| r != rev)
                    {
                        return Err("manifest and lock disagree".into());
                    }
                    rev = pkg
                        .get("revision")
                        .and_then(|v| v.as_str())
                        .ok_or("missing locked revision")?
                        .to_owned();
                }
                let id = pin(root, name, url, &rev, locked)?;
                lock += &format!(
                    "source = {}\nrevision = {}\nchecksum = {}\nrequested = {}\n\n",
                    quote(&format!("git+{url}")),
                    quote(&id),
                    quote(&format!("git-tree:{id}")),
                    quote(get("rev").unwrap_or("HEAD"))
                );
            }
            _ => return Err(format!("{name}: expected path or git source")),
        }
    }
    if locked {
        if previous
            .as_deref()
            .is_none_or(|text| text.replace("\r\n", "\n") != lock)
        {
            return Err("kyna.toml and kyna.lock disagree".into());
        }
        return Ok(());
    }
    project::replace(&lockfile, lock.as_bytes()).map_err(|e| e.to_string())?;
    if command != "install" {
        if let Err(e) = project::replace(&manifest, doc.to_string().as_bytes()) {
            if let Some(old) = previous {
                project::replace(&lockfile, old.as_bytes()).map_err(|e| e.to_string())?;
            } else {
                fs::remove_file(&lockfile).map_err(|e| e.to_string())?;
            }
            return Err(e.to_string());
        }
    }
    Ok(())
}

pub fn packages(source: &Path) -> Result<HashMap<String, Option<PathBuf>>> {
    let mut packages = HashMap::new();
    let source = kyna_sdk::modules::canonical(source);
    let Some(root) = source.ancestors().find(|p| p.join("kyna.toml").is_file()) else {
        return Ok(packages);
    };
    let info = fs::read_to_string(root.join("kyna.toml"))
        .map_err(|e| e.to_string())?
        .parse::<toml::Table>()
        .map_err(|e| e.to_string())?;
    let mut lock = None;
    if let Some(deps) = info.get("dependencies").and_then(|v| v.as_table()) {
        for (name, spec) in deps {
            if !scaffold::simple(name) {
                return Err(format!("invalid dependency name '{name}'"));
            }
            let dir = if let Some(p) = spec.get("path").and_then(|v| v.as_str()) {
                Some(root.join(p))
            } else if let Some(url) = spec.get("git").and_then(|v| v.as_str()) {
                if lock.is_none() {
                    lock = Some(match fs::read_to_string(root.join("kyna.lock")) {
                        Ok(text) => text.parse::<toml::Table>().map_err(|e| e.to_string())?,
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
                        Err(e) => return Err(format!("ky install: {e}")),
                    });
                }
                let source = format!("git+{url}");
                let requested = spec.get("rev").and_then(|v| v.as_str()).unwrap_or("HEAD");
                let package = lock
                    .as_ref()
                    .and_then(|t| t.get("package"))
                    .and_then(|p| p.as_array())
                    .and_then(|pk| {
                        pk.iter().find(|r| {
                            r.get("name").and_then(|n| n.as_str()) == Some(name)
                                && r.get("source").and_then(|n| n.as_str()) == Some(source.as_str())
                                && r.get("requested")
                                    .and_then(|v| v.as_str())
                                    .is_none_or(|rev| rev == requested)
                        })
                    });
                if let Some(package) = package {
                    let rev = package
                        .get("revision")
                        .and_then(|p| p.as_str())
                        .filter(|s| {
                            matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
                        })
                        .ok_or("invalid locked revision")?;
                    Some(root.join(".kyna/git").join(name).join(rev))
                } else {
                    None
                }
            } else {
                return Err(format!("{name}: expected path or git source"));
            };
            packages.insert(name.clone(), dir);
        }
    }
    Ok(packages)
}
