mod bundle;
mod check;
mod dependencies;
mod dev;
mod metrics;
mod project;
use metrics::Metrics;
mod repl;
mod run_child;
mod scaffold;
mod self_manage;
mod source_tools;

use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, IsTerminal, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "Usage: ky check [<source>|-] [--source-name PATH] [--diagnostic-format json]\n       ky build [<source>] [-o <executable> | --bundle <directory> | --gui-project <directory>]\n       ky build <source> --target wasm32-unknown-unknown --export NAME... -o <library.wasm>\n       ky [run] <source> [-- <arguments>]\n       ky dev\n       ky repl\n       ky serve [--host <address>] [--port <port>]\n       ky tokens|inspect|ast|hir|mir <source>|- [--json]\n       ky fmt [--check] <path>\n       ky new|init [directory] [--template minimal|backend]\n       ky generate repo|route NAME [options]\n       ky doctor [--json]\n       ky add|remove NAME [options]\n       ky install [--locked]\n       ky self update|uninstall [--prefix PATH]";

const CHECK_HELP: &str = "Usage: ky check [<source>|-] [options]

Check a source file, a project entry, or standard input (-).
With no source, use the current project's entry.

Options:
  --source-name PATH              Set the source name for standard input
  --types                         Print compiler-resolved identifier types as JSON
  --source-overlay PATH           Read source overlays from a TOML file";

const BUILD_HELP: &str = "Usage: ky build [<source>|-] [options]

Build a source file, a project entry, or standard input (-).
With no source, use the current project's entry.

Options:
  -o, --output PATH               Write a native executable (required for native builds from stdin)
  --bundle DIRECTORY              Write a standalone bundle
  --gui-project DIRECTORY         Export a GUI project
  --target wasm32-unknown-unknown  Build a standalone WebAssembly library with -o
  --export NAME                   Export a scalar function (repeat for each name)";

const COMPILATION_HELP_OPTIONS: &str = "  --module-path PATH              Add a module search path
  --diagnostic-format text|json    Select the diagnostic format
  --json                          Select JSON diagnostics
  --color auto|always|never       Control diagnostic color
  --no-color                      Disable diagnostic color
  --metrics-file PATH             Write timing metrics
  -h, --help                      Print help";

fn is_help(arg: &OsString) -> bool {
    arg == "--help" || arg == "-h"
}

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
    wasm: bool,
    exports: Vec<String>,
    bundle: Option<PathBuf>,
    source_name: Option<PathBuf>,
    overlay: Option<PathBuf>,
    module_paths: Vec<PathBuf>,
    types: bool,
    json: bool,
    color: Option<bool>,
    metrics: Option<PathBuf>,
    arguments: Vec<OsString>,
    host: Option<String>,
    port: Option<u16>,
}

impl Options {
    fn parse(args: &[OsString]) -> Result<Option<Self>, String> {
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
            wasm: false,
            exports: vec![],
            bundle: None,
            source_name: None,
            overlay: None,
            module_paths: Vec::new(),
            types: false,
            json: false,
            color: None,
            metrics: None,
            arguments: Vec::new(),
            host: None,
            port: None,
        };
        let help = match action {
            Action::Check => Some(CHECK_HELP),
            Action::Build => Some(BUILD_HELP),
            Action::Run | Action::Serve => None,
        };
        let mut iter = rest.iter();
        while let Some(arg) = iter.next() {
            if let Some(help) = help.filter(|_| is_help(arg)) {
                println!("{help}\n{COMPILATION_HELP_OPTIONS}");
                return Ok(None);
            }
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
                Some("--target") if action == Action::Build => {
                    if value()?.to_str() != Some("wasm32-unknown-unknown") {
                        return Err("expected --target wasm32-unknown-unknown".into());
                    }
                    options.wasm = true;
                }
                Some("--export") if action == Action::Build => options
                    .exports
                    .push(value()?.to_string_lossy().into_owned()),
                Some("--gui-project") if action == Action::Build => {
                    options.gui_project = Some(value()?.into())
                }
                Some("--module-path") => options.module_paths.push(value()?.into()),
                Some("--types") if action == Action::Check => options.types = true,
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
                Some("--metrics-file") => options.metrics = Some(value()?.into()),
                Some("--no-color") => options.color = Some(false),
                Some("--color") => {
                    options.color = match value()?.to_str() {
                        Some("always") => Some(true),
                        Some("never") => Some(false),
                        Some("auto") => None,
                        _ => return Err("expected --color always, never, or auto".into()),
                    }
                }
                Some("--quiet" | "--no-interactive") => (),
                Some(flag) if flag.starts_with('-') && flag != "-" => {
                    return Err(format!("unknown option {flag}\n{USAGE}"))
                }
                _ if options.source.is_none() => options.source = Some(arg.into()),
                _ => return Err(USAGE.into()),
            }
        }
        if options.wasm
            && (options.output.is_none()
                || options.bundle.is_some()
                || options.gui_project.is_some())
        {
            return Err("WebAssembly requires -o <library.wasm> and cannot be bundled or exported as a GUI project".into());
        }
        if !options.wasm && !options.exports.is_empty() {
            return Err("--export requires --target wasm32-unknown-unknown".into());
        }
        Ok(Some(options))
    }
}

fn run(args: &[OsString]) -> Result<ExitCode, String> {
    if matches!(args, [arg] if is_help(arg)) {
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
    let Some(options) = Options::parse(args)? else {
        return Ok(ExitCode::SUCCESS);
    };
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
        ..Default::default()
    };
    let packages = dependencies::packages(&name)?;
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
    if let Some(metrics) = &options.metrics {
        if project::same_file(&path, metrics) {
            return Err("choose a metrics file distinct from the source".into());
        }
        if options.action == Action::Build {
            let default_output = path.with_extension(env::consts::EXE_EXTENSION);
            let destination = options
                .output
                .as_ref()
                .or(options.bundle.as_ref())
                .or(options.gui_project.as_ref())
                .unwrap_or(&default_output);
            if project::same_file(metrics, destination)
                || kyna_sdk::modules::canonical(metrics)
                    == kyna_sdk::modules::canonical(destination)
            {
                return Err("choose separate destinations for the build and metrics".into());
            }
        }
    }
    let mut metrics = Metrics::new(options.metrics.as_deref());
    let checked = kyna_sdk::modules::ModuleProgram::check_indexed(
        &name,
        &code,
        &modules,
        &packages,
        options.types,
    );
    metrics.record("check");
    metrics.save(false)?;
    let program = checked.map_err(|e| {
        let message = check::render(&e, options.json);
        let color = options.color.unwrap_or_else(|| {
            io::stderr().is_terminal()
                && env::var_os("NO_COLOR").is_none()
                && env::var("TERM").as_deref() != Ok("dumb")
        });
        if color && !options.json {
            format!("\x1b[31m{message}\x1b[0m")
        } else {
            message
        }
    })?;
    match options.action {
        Action::Check if options.types => check::print_types(&name, &program),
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
                metrics.record("native_build");
                metrics.save(false)?;
                return Ok(ExitCode::SUCCESS);
            }
            if let Some(directory) = options.gui_project {
                if options.output.is_some() {
                    return Err("choose either --gui-project or --output".into());
                }
                program.export_gui_project(&directory)?;
                metrics.record("export_gui_project");
                metrics.save(false)?;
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
            if options.wasm {
                let exports = options
                    .exports
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>();
                program
                    .build_wasm(&output, &exports)
                    .map_err(|error| check::render(&error, options.json))?;
                metrics.record("wasm_build");
            } else {
                program
                    .build_with_phases(&output, metrics.native_stages())
                    .map_err(|e| format!("{}: {e}", name.display()))?;
            }
        }
        Action::Run | Action::Serve => {
            let environment = if stdin {
                vec![]
            } else {
                project::server_options(&path, options.host, options.port)?
            };
            let status = program
                .with_executable(|program| {
                    metrics.record("native_build");
                    let mut command = std::process::Command::new(program);
                    if let Some(color) = options.color {
                        command.env("KYNA_COLOR", if color { "always" } else { "never" });
                    }
                    command.args(&options.arguments).envs(environment);
                    if options.json {
                        command.env("KYNA_DIAGNOSTIC_FORMAT", "json");
                    }
                    run_child::run(&mut command).map_err(|e| e.to_string())
                })
                .map_err(|e| format!("{}: {e}", name.display()))?;
            metrics.record("native_execute");
            metrics.save(true)?;
            return Ok(ExitCode::from(
                status
                    .code()
                    .and_then(|c| u8::try_from(c).ok())
                    .unwrap_or(1),
            ));
        }
    }
    if options.action == Action::Build {
        metrics.record("native_build");
        metrics.save(false)?;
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
            "--metrics-file"
            | "--color"
            | "--module-path"
            | "--source-overlay"
            | "--source-name"
            | "--diagnostic-format" => i += 2,
            "check" | "build" | "run" | "serve" | "dev" | "tokens" | "inspect" | "fmt" | "self"
            | "doctor" | "generate" | "ast" | "hir" | "mir" | "new" | "init" | "add" | "remove"
            | "install" | "repl"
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

pub fn main() -> ExitCode {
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
