use std::{env, fmt::Write, fs, path::Path};

fn collect(root: &Path, directory: &Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() == ".DS_Store" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, files);
        } else if path.extension().is_none_or(|ext| ext != "kyc") {
            files.push(path.strip_prefix(root).unwrap().to_owned());
        }
    }
}

fn main() {
    let root = Path::new("../../templates").canonicalize().unwrap();
    println!("cargo:rerun-if-changed=../../templates");
    let mut paths = Vec::new();
    collect(&root, &root, &mut paths);
    paths.sort();
    let mut code = String::from("&[\n");
    for path in paths {
        let key = path.to_string_lossy().replace('\\', "/");
        writeln!(code, "({key:?}, include_str!({:?})),", root.join(path)).unwrap();
    }
    code.push(']');
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("templates.rs"),
        code,
    )
    .unwrap();
}
