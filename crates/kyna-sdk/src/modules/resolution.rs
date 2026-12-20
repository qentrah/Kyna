use super::{canonical, ModuleOptions};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

type Resolution = Result<PathBuf, (&'static str, String)>;

pub(super) fn resolve(
    importer: &Path,
    request: &str,
    options: &ModuleOptions,
    package_roots: &HashMap<String, Option<PathBuf>>,
) -> Resolution {
    let path = Path::new(request);
    let explicit = matches!(
        path.components().next(),
        Some(Component::CurDir | Component::ParentDir | Component::RootDir | Component::Prefix(_))
    );
    let (name, member) = request.split_once('/').unwrap_or((request, ""));
    if !explicit {
        let package = options
            .packages
            .get(name)
            .map(Some)
            .or_else(|| package_roots.get(name).map(Option::as_ref));
        if let Some(package) = package {
            return resolve_package(request, name, member, package, options);
        }
    }

    let dir = importer.parent().unwrap_or(Path::new("."));
    let roots = std::iter::once(dir).chain(
        options
            .paths
            .iter()
            .filter(|_| !explicit)
            .map(PathBuf::as_path),
    );
    let candidates = roots.flat_map(|root| {
        spellings(
            root.join(path),
            &["kyna.d", "kyna", "d.ky", "ky.d", "ky", "t.ky"],
        )
    });
    select(request, candidates, options, None, || {
        if request == name && dependency_name(name) {
            format!("package '{name}' is not declared in [dependencies]")
        } else {
            format!("cannot resolve module '{request}'")
        }
    })
}

fn resolve_package(
    request: &str,
    name: &str,
    member: &str,
    package: Option<&PathBuf>,
    options: &ModuleOptions,
) -> Resolution {
    let root = package
        .and_then(|path| path.canonicalize().ok())
        .filter(|path| path.is_dir())
        .ok_or_else(|| {
            let mut message = format!("package '{name}' is not installed; run 'ky install'");
            if name != request {
                message.push_str(&format!("; requested module '{request}'"));
            }
            if let Some(path) = package {
                message.push_str(&format!("; package root '{}'", path.display()));
            }
            ("K4005", message)
        })?;
    let path = if member.is_empty() {
        let manifest_path = root.join("kyna.toml");
        let manifest = fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok());
        let entry = manifest
            .as_ref()
            .and_then(|table| table.get("project"))
            .and_then(|project| project.get("entry"))
            .and_then(|entry| entry.as_str())
            .filter(|entry| !entry.is_empty())
            .ok_or_else(|| {
                (
                    "K4001",
                    format!(
                        "cannot resolve module '{request}': expected [project].entry in '{}'",
                        manifest_path.display()
                    ),
                )
            })?;
        root.join(entry)
    } else {
        root.join(member)
    };
    select(
        request,
        spellings(path, &["kyna", "ky", "t.ky"]),
        options,
        Some(&root),
        || {
            format!(
                "cannot resolve module '{request}' in package '{}'",
                root.display()
            )
        },
    )
}

fn spellings(base: PathBuf, suffixes: &'static [&str]) -> impl Iterator<Item = PathBuf> {
    let suffixes = if base.extension().is_none() {
        suffixes
    } else {
        &[]
    };
    std::iter::once(base.clone()).chain(
        suffixes
            .iter()
            .map(move |suffix| base.with_extension(suffix)),
    )
}

fn select(
    request: &str,
    candidates: impl IntoIterator<Item = PathBuf>,
    options: &ModuleOptions,
    package_root: Option<&Path>,
    missing: impl FnOnce() -> String,
) -> Resolution {
    let mut seen = HashSet::new();
    let mut tried = Vec::new();
    let mut matches = Vec::new();
    for candidate in candidates {
        let on_disk = fs::metadata(&candidate)
            .is_ok_and(|entry| entry.is_file() || package_root.is_none() && entry.is_dir());
        if !on_disk && options.overlays.is_empty() {
            tried.push(candidate);
            continue;
        }
        let path = canonical(&candidate);
        let allowed = package_root.is_none_or(|root| path.starts_with(root));
        if allowed && (on_disk || options.overlays.contains_key(&path)) {
            if seen.insert(path.clone()) {
                matches.push(path);
            }
        } else {
            tried.push(candidate);
        }
    }
    match matches.len() {
        0 => {
            tried.retain(|path| seen.insert(canonical(path)));
            Err(("K4001", format!("{}; tried {}", missing(), describe(&tried))))
        }
        1 => Ok(matches.pop().unwrap()),
        _ => Err((
            "K4006",
            format!(
                "ambiguous module '{request}'; matches {}; use an explicit path with the full filename",
                describe(&matches)
            ),
        )),
    }
}

fn describe(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| format!("'{}'", path.display()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn dependency_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
        && ![".kyna", ".ky", ".kyna.d", ".ky.d"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
}
