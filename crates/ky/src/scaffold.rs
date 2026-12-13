use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

mod route;

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/templates.rs"));
type Result<T> = std::result::Result<T, String>;

pub fn dispatch(args: &[OsString]) -> Option<ExitCode> {
    let command = args.first()?.to_str()?;
    if !matches!(
        command,
        "create" | "new" | "init" | "generate" | "doctor" | "--version" | "-V"
    ) {
        return None;
    }
    let mut args: Vec<_> = args[1..]
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let json = flag(&mut args, "--json");
    flag(&mut args, "--no-color");
    if !matches!(command, "create" | "init" | "new") {
        flag(&mut args, "--no-interactive");
    }
    let result = match command {
        "--version" | "-V" => {
            println!("ky {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "create" | "new" | "init" => new_project(command, args),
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
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        println!(
            "Usage: ky {command} [directory] [--template default|minimal|backend] [--no-git] [--no-interactive] [--quiet] [--force]"
        );
        if command == "create" {
            println!("Choose a template and install its dependencies. The default is minimal.");
        }
        return Ok(());
    }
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
        None if terminal => loop {
            match prompt(
                "Template  [1] minimal (default)  [2] backend\nChoose a number or name [1]  ",
            )?
            .as_str()
            {
                "" | "1" | "default" | "minimal" => break "minimal".into(),
                "2" | "backend" => break "backend".into(),
                _ => eprintln!("Choose 1 for minimal or 2 for backend."),
            }
        },
        None => "minimal".into(),
    };
    let kind = match kind.as_str() {
        "" | "default" => "minimal",
        other => other,
    };
    let root = env::current_dir().map_err(|e| e.to_string())?.join(dir);
    let name = scaffold(&root, kind, force)?;
    if command == "create" {
        crate::dependencies::install(&root).map_err(|e| {
            format!(
                "created {name}, but dependency setup failed: {e}. Retry with `ky install` in {}",
                root.display()
            )
        })?;
    }
    if git && Command::new("git").arg("--version").output().is_ok() {
        execute(&root, "git", &["init", "--quiet"])?;
    }
    if !quiet {
        let next = if kind == "backend" { "dev" } else { "run" };
        println!(
            "Created {name}\n  Template  {kind}\n  Location  {}\n  Entry     src/main.kyna\n\nOpen the project directory and run `ky {next}`.",
            root.display()
        );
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
        return route::generate(args, quiet);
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
