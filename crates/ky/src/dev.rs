use crate::{dependencies, project, scaffold};
use kyna_sdk::modules::{ModuleOptions, ModuleProgram};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, SystemTime},
};

type Snapshot = BTreeMap<PathBuf, (SystemTime, u64)>;

fn files(path: &Path, snapshot: &mut Snapshot) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            if !matches!(
                entry.file_name().to_str(),
                Some(".git" | ".kyna" | "target" | "build" | "node_modules")
            ) {
                files(&path, snapshot)?;
            }
        } else if kind.is_file()
            && (matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("kyna" | "ky")
            ) || matches!(
                path.file_name().and_then(|s| s.to_str()),
                Some("kyna.toml" | "kyna.lock")
            ))
        {
            let meta = entry.metadata()?;
            snapshot.insert(path, (meta.modified()?, meta.len()));
        }
    }
    Ok(())
}

struct Application(Option<Child>);

impl Application {
    fn stop(&mut self) -> io::Result<()> {
        if let Some(mut child) = self.0.take() {
            if child.try_wait()?.is_none() {
                child.kill()?;
            }
            child.wait()?;
        }
        Ok(())
    }
}

impl Drop for Application {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn compile(root: &Path, executable: &Path, no_color: bool, quiet: bool) -> Result<Command, String> {
    let entry = project::entry(root)?;
    let text = fs::read_to_string(&entry).map_err(|e| e.to_string())?;
    let options = ModuleOptions {
        packages: dependencies::packages(&entry)?,
        ..Default::default()
    };
    let config = project::server_options(&entry, None, None)?;
    ModuleProgram::check(&entry, &text, &options)
        .map_err(|e| e.to_string())?
        .build(executable)?;
    let mut command = Command::new(executable);
    command.current_dir(root).envs(config);
    if quiet {
        command.env("KYNA_QUIET", "1");
    }
    if no_color {
        command.env("KYNA_COLOR", "never");
    }
    Ok(command)
}

pub fn run(args: &[OsString]) -> Result<ExitCode, String> {
    if args.iter().any(|s| {
        !matches!(
            s.to_str(),
            Some("--no-color" | "--no-interactive" | "--quiet")
        )
    }) {
        return Err("ky dev accepts --quiet, --no-color, and --no-interactive".into());
    }
    let no_color = args.iter().any(|s| s == "--no-color");
    let quiet = args.iter().any(|s| s == "--quiet");
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).map_err(|e| e.to_string())?;
    let root = scaffold::root()?;
    let work = tempfile::tempdir().map_err(|e| e.to_string())?;
    let app = |version| {
        work.path()
            .join(format!("server-{version}{}", env::consts::EXE_SUFFIX))
    };
    let mut version = 0;
    let mut snapshot = Snapshot::new();
    files(&root, &mut snapshot).map_err(|e| e.to_string())?;
    let mut server = Application(Some(
        compile(&root, &app(version), no_color, quiet)?
            .spawn()
            .map_err(|e| e.to_string())?,
    ));
    if !quiet {
        eprintln!("Watching for changes");
    }
    while !stop.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(150));
        let mut next = Snapshot::new();
        if files(&root, &mut next).is_err() || next == snapshot {
            continue;
        }
        snapshot = next;
        let candidate = 1 - version;
        match compile(&root, &app(candidate), no_color, quiet) {
            Err(error) => {
                eprintln!("{error}\nCheck failed · keeping the last good server running.")
            }
            Ok(mut command) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                if !quiet {
                    eprintln!("Check passed · restarting server.");
                }
                server.stop().map_err(|e| e.to_string())?;
                server.0 = Some(command.spawn().map_err(|e| e.to_string())?);
                version = candidate;
            }
        }
    }
    Ok(ExitCode::from(130))
}
