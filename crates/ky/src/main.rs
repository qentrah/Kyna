mod bundle;
mod check;
mod dependencies;
mod dev;
mod project;
mod repl;
mod run_child;
mod scaffold;
mod self_manage;
mod source_tools;

use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "Usage: ky check [<source>|-] [--source-name PATH] [--diagnostic-format json]\n       ky build [<source>] [-o <executable> | --bundle <directory> | --gui-project <directory>]\n       ky [run] <source> [-- <arguments>]\n       ky dev\n       ky repl\n       ky serve [--host <address>] [--port <port>]\n       ky tokens|inspect|ast|hir|mir <source>|- [--json]\n       ky fmt [--check] <path>\n       ky new|init [directory] [--template minimal|backend]\n       ky generate repo|route NAME [options]\n       ky doctor [--json]\n       ky add|remove NAME [options]\n       ky install [--locked]\n       ky self update|uninstall [--prefix PATH]";
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Check,
    Build,
    Run,
    Serve,
}

struct Options {
    action: Action,
    source: Option<PathBuf>,
    output: Option<PathBuf>,
    gui_project: Option<PathBuf>,
    bundle: Option<PathBuf>,
    source_name: Option<PathBuf>,
    overlay: Option<PathBuf>,
    module_paths: Vec<PathBuf>,
    json: bool,
    arguments: Vec<OsString>,
    host: Option<String>,
    port: Option<u16>,
}

impl Options {
    fn parse(args: &[OsString]) -> Result<Self, String> {
        let (action, rest) = match args.split_first() {
            Some((first, rest)) if first == "check" => (Action::Check, rest),
            Some((first, rest)) if first == "build" => (Action::Build, rest),
            Some((first, rest)) if first == "serve" => (Action::Serve, rest),
            Some((first, rest)) if first == "run" => (Action::Run, rest),
            Some(_) => (Action::Run, args),
            None => return Err(USAGE.into()),
        };
        let mut options = Self {
            action,
            source: None,
            output: None,
            gui_project: None,
            bundle: None,
            source_name: None,
            overlay: None,
            module_paths: Vec::new(),
            json: false,
            arguments: Vec::new(),
            host: None,
            port: None,
        };
        let mut iter = rest.iter();
        while let Some(arg) = iter.next() {
            let mut value = || {
                iter.next()
                    .ok_or_else(|| format!("{} requires a value", arg.to_string_lossy()))
            };
            match arg.to_str() {
                Some("--") if action == Action::Run => {
                    options.arguments.extend(iter.cloned());
                    break;
                }
                Some("--output" | "-o") if action == Action::Build => {
                    options.output = Some(value()?.into())
                }
                Some("--source-name") if action == Action::Check => {
                    options.source_name = Some(value()?.into())
                }
                Some("--bundle") if action == Action::Build => {
                    options.bundle = Some(value()?.into())
                }
                Some("--gui-project") if action == Action::Build => {
                    options.gui_project = Some(value()?.into())
                }
                Some("--module-path") => options.module_paths.push(value()?.into()),
                Some("--source-overlay") if action == Action::Check => {
                    options.overlay = Some(value()?.into())
                }
                Some("--json" | "--diagnostic-format=json") => options.json = true,
                Some("--diagnostic-format") => {
                    options.json = match value()?.to_str() {
                        Some("json") => true,
                        Some("text") => false,
                        _ => return Err("expected --diagnostic-format text or json".into()),
                    };
                }
                Some("--host") if action == Action::Serve => {
                    options.host = Some(value()?.to_string_lossy().into_owned())
                }
                Some("--port") if action == Action::Serve => {
                    options.port = Some(
                        value()?
                            .to_str()
                            .and_then(|s| s.parse().ok())
                            .filter(|n| *n != 0)
                            .ok_or("port must be between 1 and 65535")?,
                    )
                }
                Some("--no-color" | "--quiet" | "--no-interactive") => (),
                Some(flag) if flag.starts_with('-') && flag != "-" => {
                    return Err(format!("unknown option {flag}\n{USAGE}"))
                }
                _ if options.source.is_none() => options.source = Some(arg.into()),
                _ => return Err(USAGE.into()),
            }
        }
        Ok(options)
    }
}

fn run(args: &[OsString]) -> Result<ExitCode, String> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    if let [cmd, rest @ ..] = args {
        if cmd == "repl" {
            return repl::run(rest).map(|()| ExitCode::SUCCESS);
        }
        if cmd == "self" {
            return self_manage::run(rest);
        }
        if cmd == "dev" {
            return dev::run(rest);
        }
        if cmd == "run"
            && rest.first().is_some_and(|arg| arg == "dev")
            && !Path::new("dev").exists()
        {
            return dev::run(&rest[1..]);
        }
    }
    if let Some(exit) = scaffold::dispatch(args).or_else(|| dependencies::dispatch(args)) {
        return Ok(exit);
    }
    if let Some(result) = source_tools::dispatch(args) {
        return result.map(|_| ExitCode::SUCCESS);
    }
    let options = Options::parse(args)?;
    let path = match options.source {
        Some(path) if path.join("kyna.toml").is_file() => project::entry(&path)?,
        Some(path) => path,
        None => project::entry(Path::new("."))?,
    };
    let stdin = path == Path::new("-");
    let name = if stdin {
        options
            .source_name
            .as_deref()
            .unwrap_or(Path::new("<stdin>"))
            .to_owned()
    } else {
        path.canonicalize().unwrap_or_else(|_| path.clone())
    };
    let mut modules = kyna_sdk::modules::ModuleOptions {
        paths: options.module_paths,
        packages: dependencies::packages(&name)?,
        ..Default::default()
    };
    if let Some(overlay) = options.overlay {
        match project::overlays(&overlay) {
            Ok(map) => modules.overlays = map,
            Err(message) => {
                eprintln!("{}", check::usage(&name, &message, options.json));
                return Ok(ExitCode::from(2));
            }
        }
    }
    let code = if stdin {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        text
    } else if path.is_dir() {
        String::new()
    } else if let Some(source) = modules.overlays.get(&kyna_sdk::modules::canonical(&name)) {
        source.clone()
    } else {
        fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
    };
    let program = kyna_sdk::modules::ModuleProgram::check(&name, &code, &modules)
        .map_err(|e| check::render(&e, options.json))?;
    match options.action {
        Action::Check => (),
        Action::Build => {
            if let Some(directory) = options.bundle {
                if options.gui_project.is_some() || options.output.is_some() {
                    return Err("choose a single build output".into());
                }
                if let Err(bundle::Error(code, message)) =
                    bundle::build(&name, &program, &directory)
                {
                    eprintln!(
                        "{}",
                        check::project_error(&name, code, &message, options.json)
                    );
                    return Ok(ExitCode::from(2));
                }
                return Ok(ExitCode::SUCCESS);
            }
            if let Some(directory) = options.gui_project {
                if options.output.is_some() {
                    return Err("choose either --gui-project or --output".into());
                }
                program.export_gui_project(&directory)?;
                return Ok(ExitCode::SUCCESS);
            }
            let output = match options.output {
                Some(output) => output,
                None if stdin => return Err("building from stdin requires -o <executable>".into()),
                None => path.with_extension(env::consts::EXE_EXTENSION),
            };
            if !stdin && project::same_file(&path, &output) {
                return Err(
                    "source and output refer to the same file; choose another output with -o"
                        .into(),
                );
            }
            program
                .build(&output)
                .map_err(|e| format!("{}: {e}", name.display()))?;
        }
        Action::Run | Action::Serve => {
            let environment = if stdin {
                vec![]
            } else {
                project::server_options(&path, options.host, options.port)?
            };
            let status = program
                .with_executable(|program| {
                    let mut command = std::process::Command::new(program);
                    command.args(&options.arguments).envs(environment);
                    if options.json {
                        command.env("KYNA_DIAGNOSTIC_FORMAT", "json");
                    }
                    run_child::run(&mut command).map_err(|e| e.to_string())
                })
                .map_err(|e| format!("{}: {e}", name.display()))?;
            return Ok(ExitCode::from(
                status
                    .code()
                    .and_then(|c| u8::try_from(c).ok())
                    .unwrap_or(1),
            ));
        }
    }
    Ok(ExitCode::SUCCESS)
}

// The desktop CLI accepts global options on either side of its subcommand.
fn command_arguments() -> Vec<OsString> {
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    let mut i = 0;
    while let Some(arg) = args.get(i).and_then(|s| s.to_str()) {
        match arg {
            "--no-color"
            | "--no-interactive"
            | "--quiet"
            | "--json"
            | "--diagnostic-format=json" => i += 1,
            "--module-path" | "--source-overlay" | "--source-name" | "--diagnostic-format" => {
                i += 2
            }
            "check" | "build" | "run" | "serve" | "dev" | "tokens" | "inspect" | "fmt" | "self"
            | "doctor" | "generate" | "ast" | "hir" | "mir" | "new" | "init" | "add" | "remove"
            | "install"
                if i > 0 =>
            {
                args[..=i].rotate_right(1);
                break;
            }
            _ => break,
        }
    }
    args
}

fn main() -> ExitCode {
    match run(&command_arguments()) {
        Ok(code) => code,
        Err(error) => {
            if !error.is_empty() {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}
