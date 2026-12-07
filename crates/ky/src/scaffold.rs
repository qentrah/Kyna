use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/templates.rs"));
type Result<T> = std::result::Result<T, String>;

pub fn dispatch(args: &[OsString]) -> Option<ExitCode> {
    let command = args.first()?.to_str()?;
    if !matches!(
        command,
        "new" | "init" | "generate" | "doctor" | "--version" | "-V"
    ) {
        return None;
    }
    let mut args: Vec<_> = args[1..]
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let json = flag(&mut args, "--json");
    flag(&mut args, "--no-color");
    if !matches!(command, "init" | "new") {
        flag(&mut args, "--no-interactive");
    }
    let result = match command {
        "--version" | "-V" => {
            println!("ky {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "new" | "init" => new_project(command, args),
        "doctor" => doctor(&args, json),
        _ => generate(args),
    };
    Some(match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            if json {
                eprintln!(
                    "{}",
                    serde_json::json!({"diagnostics":[{"code":"KPROJECT1001","message":message,"category":"project","severity":"error"}]})
                );
            } else {
                eprintln!("ky {command}: {message}");
            }
            ExitCode::from(2)
        }
    })
}

pub(crate) fn flag(args: &mut Vec<String>, flag: &str) -> bool {
    if let Some(i) = args.iter().position(|s| s == flag) {
        args.remove(i);
        true
    } else {
        false
    }
}

pub(crate) fn option(args: &mut Vec<String>, flag: &str) -> Result<Option<String>> {
    let Some(i) = args.iter().position(|s| s == flag) else {
        return Ok(None);
    };
    args.remove(i);
    if i == args.len() || args[i].starts_with("--") {
        return Err(format!("{flag} requires a value"));
    }
    Ok(Some(args.remove(i)))
}

fn prompt(message: &str) -> Result<String> {
    print!("{message}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    if io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?
        == 0
    {
        return Err("input closed".into());
    }
    Ok(line.trim().to_owned())
}

fn new_project(command: &str, mut args: Vec<String>) -> Result<()> {
    let noninteractive = flag(&mut args, "--no-interactive");
    let template = option(&mut args, "--template")?;
    let git = !flag(&mut args, "--no-git");
    let force = flag(&mut args, "--force");
    let quiet = flag(&mut args, "--quiet");
    let terminal = !noninteractive && io::stdin().is_terminal() && io::stdout().is_terminal();
    let dir = match args.as_slice() {
        [dir] if !dir.starts_with('-') => dir.clone(),
        [] if command == "init" => ".".into(),
        [] if terminal => prompt("Project directory  ")?,
        [] => return Err("project name is required in non-interactive mode".into()),
        _ => return Err("expected a project directory".into()),
    };
    if dir.is_empty() {
        return Err("enter a project directory".into());
    }
    let kind = match template {
        Some(kind) => kind,
        None if terminal => prompt("Template [minimal/backend] (minimal)  ")?,
        None => "minimal".into(),
    };
    let kind = if kind.is_empty() { "minimal" } else { &kind };
    let root = env::current_dir().map_err(|e| e.to_string())?.join(dir);
    let name = scaffold(&root, kind, force)?;
    if git && Command::new("git").arg("--version").output().is_ok() {
        execute(&root, "git", &["init", "--quiet"])?;
    }
    if !quiet {
        let next = if kind == "backend" { "dev" } else { "run" };
        println!("Created {name}\n  Template  {kind}\n  Location  {}\n  Entry     src/main.kyna\n\nOpen the project directory and run `ky {next}`.", root.display());
    }
    Ok(())
}

fn scaffold(root: &Path, kind: &str, force: bool) -> Result<String> {
    if !matches!(kind, "minimal" | "backend") {
        return Err(format!("unknown template '{kind}'"));
    }
    if root.exists() {
        for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            if !force
                || !matches!(
                    name.to_str(),
                    Some(
                        ".git"
                            | ".gitignore"
                            | ".vscode"
                            | "README.md"
                            | "kyna.toml"
                            | "src"
                            | "tests"
                            | ".env.example"
                            | "AGENTS.md"
                    )
                )
            {
                return Err(format!(
                    "refusing to overwrite '{}'",
                    entry.path().display()
                ));
            }
        }
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid project directory")?;
    let prefix = format!("{kind}/");
    // Validate all existing ancestors before writing through --force.
    for (key, _) in FILES {
        if let Some(relative) = key.strip_prefix(&prefix) {
            let path = root.join(relative);
            for ancestor in path.ancestors().take_while(|p| *p != root) {
                if ancestor.is_symlink() {
                    return Err(format!(
                        "refusing to replace symlink {}",
                        ancestor.display()
                    ));
                }
            }
        }
    }
    let quoted_name = serde_json::to_string(name).map_err(|e| e.to_string())?;
    for (key, content) in FILES {
        let Some(relative) = key.strip_prefix(&prefix) else {
            continue;
        };
        let path = root.join(relative);
        let text = match relative {
            "kyna.toml" => content.replacen(
                &format!("name = \"{kind}\""),
                &format!("name = {quoted_name}"),
                1,
            ),
            "src/routes/home.kyna" => content.replace("\"kyna-backend\"", &quoted_name),
            "README.md" => {
                content.replacen(&format!("# Kyna {kind} project"), &format!("# {name}"), 1)
            }
            _ => (*content).to_owned(),
        };
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(name.into())
}

pub fn root() -> Result<PathBuf> {
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    cwd.ancestors()
        .find(|p| p.join("kyna.toml").is_file())
        .map(Path::to_owned)
        .ok_or_else(|| "no kyna.toml found".into())
}

fn doctor(args: &[String], json: bool) -> Result<()> {
    if !args.is_empty() {
        return Err("unknown doctor option".into());
    }
    let manifest = root().ok();
    let path = env::var_os("PATH").is_some();
    let version = env!("CARGO_PKG_VERSION");
    if json {
        println!(
            "{}",
            serde_json::json!({"cli":"ok","version":version,"manifest":manifest.is_some(),"path":path})
        );
    } else {
        println!(
            "Kyna doctor\n  CLI: ok (ky {version})\n  PATH: {}\n  Project: {}",
            if path { "ok" } else { "missing" },
            manifest.map_or_else(|| "not found".into(), |p| p.display().to_string())
        );
    }
    if path {
        Ok(())
    } else {
        Err("PATH is missing".into())
    }
}

fn execute(cwd: &Path, name: &str, args: &[&str]) -> Result<()> {
    let output = Command::new(name)
        .current_dir(cwd)
        .args(args)
        .output()
        .map_err(|e| format!("{name}: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub(crate) fn simple(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.starts_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
}

fn generate(mut args: Vec<String>) -> Result<()> {
    let quiet = flag(&mut args, "--quiet");
    let kind = args.first().ok_or("expected repo or route")?.clone();
    if kind == "route" {
        return route(args, quiet);
    }
    let template = option(&mut args, "--template")?.unwrap_or_else(|| "minimal".into());
    let github = option(&mut args, "--github")?;
    let [kind, name] = args.as_slice() else {
        return Err("expected repo NAME or route NAME".into());
    };
    if kind != "repo" || !simple(name) {
        return Err("invalid repository name".into());
    }
    if let Some(repo) = &github {
        if !repo
            .split_once('/')
            .is_some_and(|(owner, name)| simple(owner) && simple(name))
        {
            return Err("use --github OWNER/REPO".into());
        }
    }
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    let root = cwd.join(name);
    if root.try_exists().map_err(|e| e.to_string())? {
        return Err("repository directory already exists".into());
    }
    execute(&cwd, "git", &["--version"])?;
    if github.is_some() {
        execute(&cwd, "gh", &["auth", "status"])?;
    }
    scaffold(&root, &template, false)?;
    fs::write(
        root.join("LICENSE"),
        include_str!("../../../LICENSE").replace("2026 Ahmed Mansour", "Project contributors"),
    )
    .map_err(|e| e.to_string())?;
    execute(&root, "git", &["init", "-b", "main"])?;
    if let Some(repo) = github {
        execute(&root, "git", &["add", "--", "."])?;
        execute(&root, "git", &["commit", "-m", "Create Kyna application"])?;
        execute(
            &root,
            "gh",
            &[
                "repo", "create", &repo, "--public", "--source", ".", "--remote", "origin",
                "--push",
            ],
        )?;
        if !quiet {
            println!("Published https://github.com/{repo}");
        }
    } else if !quiet {
        println!("Created local repository {}", root.display());
    }
    Ok(())
}

fn route(mut args: Vec<String>, quiet: bool) -> Result<()> {
    let method = option(&mut args, "--method")?
        .unwrap_or_else(|| "get".into())
        .to_ascii_lowercase();
    let url = option(&mut args, "--path")?;
    let [_, name] = args.as_slice() else {
        return Err("expected route NAME".into());
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err("invalid route name".into());
    }
    if !matches!(
        method.as_str(),
        "get" | "put" | "post" | "delete" | "patch" | "head" | "options"
    ) {
        return Err("unknown HTTP method".into());
    }
    let url = url.unwrap_or_else(|| format!("/{name}"));
    let mut params = BTreeSet::new();
    let segments = url.strip_prefix('/').ok_or("path must begin with '/'")?;
    if !segments.is_empty() {
        for part in segments.split('/') {
            if let Some(p) = part.strip_prefix(':') {
                if p.is_empty()
                    || p.as_bytes()[0].is_ascii_digit()
                    || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err("invalid path parameter".into());
                }
                if !params.insert(p) {
                    return Err(format!("duplicate parameter :{p}"));
                }
            } else if part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
            {
                return Err("invalid route path".into());
            }
        }
    }
    let routes = root()?.join("src/routes");
    let index = routes.join("index.kyna");
    let text = fs::read_to_string(&index).map_err(|e| format!("{}: {e}", index.display()))?;
    let mut alias = name.to_ascii_lowercase().replace('-', "_");
    if alias.as_bytes()[0].is_ascii_digit() {
        alias.insert(0, '_');
    }
    alias.push_str("Route");
    if text.contains(&format!("app.{method}(\"{url}\"")) {
        return Err(format!("{method} {url} is already registered"));
    }
    if text.contains(&format!(" as {alias};")) {
        return Err(format!("alias {alias} is already registered"));
    }
    let mut import = Some(format!("import \"./{name}.kyna\" as {alias};"));
    let mut route = Some(format!("    app.{method}(\"{url}\", {alias}.index);"));
    let mut updated = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        updated.push_str(line);
        let insertion = match line.trim_end_matches(['\r', '\n']) {
            "# ky:imports" => import.take(),
            "    # ky:routes" => route.take(),
            _ => None,
        };
        if let Some(insertion) = insertion {
            let newline = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
            if !line.ends_with('\n') {
                updated.push_str(newline);
            }
            updated.push_str(&insertion);
            updated.push_str(newline);
        }
    }
    if import.is_some() || route.is_some() {
        return Err("routes/index.kyna is missing its generation markers".into());
    }
    let path = routes.join(format!("{name}.kyna"));
    let mut file = fs::File::create_new(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let source=format!("# ky:route method={method} path=\"{url}\" handler=index\nexport func index(request: any): any {{\n    return http.json({{\n        route: \"{name}\",\n        method: request.method,\n        path: request.path,\n        params: request.params,\n        query: request.query\n    }});\n}}\n");
    let write = file
        .write_all(source.as_bytes())
        .and_then(|_| super::project::replace(&index, updated.as_bytes()));
    if let Err(error) = write {
        let _ = fs::remove_file(path);
        return Err(error.to_string());
    }
    if !quiet {
        println!(
            "Generated {method} {url}\n  Route  {}\n  Wired  src/routes/index.kyna",
            path.display()
        );
    }
    Ok(())
}
