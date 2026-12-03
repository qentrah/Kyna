//! Package the GUI support crate inside the compiler for standalone installs.
use std::{
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

fn embed(root: &Path, path: &Path, source: &mut String) {
    if path.is_dir() {
        let mut files: Vec<_> = fs::read_dir(path)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for file in files {
            embed(root, &file, source);
        }
    } else {
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        writeln!(
            source,
            "({relative:?},include_bytes!({:?})),",
            path.to_str().unwrap()
        )
        .unwrap();
    }
}

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut source = String::new();
    for (name, constant) in [
        ("kyna-gui", "GUI_FILES"),
        ("kyna-science", "SCIENCE_FILES"),
        ("kyna-services", "SERVICES_FILES"),
    ] {
        let root = here.join("..").join(name).canonicalize().unwrap();
        writeln!(source, "const {constant}: &[(&str,&[u8])] = &[").unwrap();
        for path in [root.join("Cargo.toml"), root.join("src")] {
            println!("cargo:rerun-if-changed={}", path.display());
            embed(&root, &path, &mut source);
        }
        source.push_str("];\n");
    }
    fs::write(out.join("gui_files.rs"), source).unwrap();
}
