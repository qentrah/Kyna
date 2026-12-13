//! Resolve the host tools once for both runtime and application compilation.
use std::{env, path::PathBuf, process::Command};

pub(super) struct Toolchain {
    pub rustc: PathBuf,
    pub sdk: Option<PathBuf>,
    linker: Option<PathBuf>,
    manifest: Option<Vec<u8>>,
}

impl Toolchain {
    pub fn resolve() -> Self {
        let mut tools = Self {
            rustc: env::var_os("RUSTC")
                .unwrap_or_else(|| "rustc".into())
                .into(),
            sdk: env::var_os("SDKROOT").map(PathBuf::from),
            linker: None,
            manifest: None,
        };
        tools.resolve_defaults();
        tools
    }

    #[cfg(not(target_os = "macos"))]
    fn resolve_defaults(&mut self) {}

    #[cfg(target_os = "macos")]
    fn resolve_defaults(&mut self) {
        use std::path::Path;
        if env::var_os("RUSTC").is_some() {
            return;
        }
        // Let rustup apply directory overrides. Skip the proxy only for an
        // official installation with a release manifest identifying rustc.
        let Some(proxy) = on_path("rustc") else {
            return;
        };
        if std::fs::read_link(&proxy).as_deref().ok() != Some(Path::new("rustup")) {
            return;
        }
        let apple_defaults =
            self.sdk.is_none() && on_path("cc").as_deref() == Some(Path::new("/usr/bin/cc"));
        std::thread::scope(|scope| {
            let sdk = apple_defaults.then(|| scope.spawn(|| xcrun(&["--show-sdk-path"])));
            let linker = apple_defaults.then(|| scope.spawn(|| xcrun(&["--find", "cc"])));
            if let Some((compiler, manifest)) = rustup_compiler(proxy.with_file_name("rustup")) {
                self.rustc = compiler;
                self.manifest = Some(manifest);
                if let (Some(sdk), Some(linker)) = (sdk, linker) {
                    if let (Ok(Some(root)), Ok(Some(cc))) = (sdk.join(), linker.join()) {
                        self.sdk = Some(root);
                        self.linker = Some(cc);
                    }
                }
            }
        });
    }

    pub fn command(&self) -> Command {
        let mut cmd = Command::new(&self.rustc);
        if let Some(sdk) = &self.sdk {
            cmd.env("SDKROOT", sdk);
        }
        if let Some(linker) = &self.linker {
            let mut arg = std::ffi::OsString::from("linker=");
            arg.push(linker);
            cmd.arg("-C").arg(arg);
        }
        cmd
    }

    pub fn identity(&self) -> Result<Vec<u8>, String> {
        if let Some(manifest) = &self.manifest {
            use sha2::{Digest, Sha256};
            return Ok(Sha256::digest(manifest).to_vec());
        }
        let output = Command::new(&self.rustc)
            .arg("-vV")
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "cannot identify Rust toolchain: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(output.stdout)
    }
}

#[cfg(target_os = "macos")]
fn on_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
}

#[cfg(target_os = "macos")]
fn query(cmd: &mut Command) -> Option<PathBuf> {
    let output = cmd.output().ok()?;
    let path = PathBuf::from(std::str::from_utf8(&output.stdout).ok()?.trim_end());
    (output.status.success() && path.is_absolute() && path.exists()).then_some(path)
}

#[cfg(target_os = "macos")]
fn xcrun(args: &[&str]) -> Option<PathBuf> {
    query(
        Command::new("/usr/bin/xcrun")
            .args(["--sdk", "macosx"])
            .args(args),
    )
}

#[cfg(target_os = "macos")]
fn rustup_compiler(rustup: PathBuf) -> Option<(PathBuf, Vec<u8>)> {
    let compiler = query(Command::new(rustup).args(["which", "rustc"]))?;
    let manifest = compiler
        .parent()?
        .parent()?
        .join("lib/rustlib/multirust-channel-manifest.toml");
    Some((compiler, std::fs::read(manifest).ok()?))
}
