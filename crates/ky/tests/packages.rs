use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn ky(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}
fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn directory_namespaces_declarations_and_source_locations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let lib = root.join("lib");
    fs::create_dir(&lib).unwrap();
    fs::write(
        lib.join("types.kyna.d"),
        "export type Count = int; print(\"ambient initializer\");",
    )
    .unwrap();
    fs::write(
        lib.join("a.ky"),
        "export default fn value(): Count {return 42;}",
    )
    .unwrap();
    fs::write(lib.join("b.kyna"),"import { value as local } from \"./a.ky\"; export fn twice(): int {return local()+value();} print(twice());").unwrap();
    fs::write(lib.join("b_test.kyna"), "invalid !!!").unwrap();
    assert_eq!(successful(ky(root, &["run", "lib"])), "84\n");
    fs::write(
        root.join("main.ky"),
        "import first, {twice} from \"./lib\"; print(first(),twice());",
    )
    .unwrap();
    assert_eq!(successful(ky(root, &["run", "main.ky"])), "84\n42 84\n");
    assert!(successful(ky(root, &["run", "lib/types.kyna.d"])).is_empty());
    fs::write(lib.join("c.ky"), "\nvar text: str = 42;").unwrap();
    let failed = ky(root, &["check", "main.ky", "--json"]);
    assert!(!failed.status.success());
    let data: serde_json::Value = serde_json::from_slice(&failed.stderr).unwrap();
    assert_eq!(
        Path::new(data["diagnostics"][0]["file"].as_str().unwrap())
            .file_name()
            .unwrap(),
        "c.ky"
    );
    assert_eq!(data["diagnostics"][0]["range"]["start"]["line"], 2);
}

#[test]
fn native_bundle_stages_declared_assets_and_rejects_escape() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir_all(root.join("assets")).unwrap();
    fs::write(
        root.join("main.kyna"),
        "print(readFile(\"assets/info.txt\"));",
    )
    .unwrap();
    fs::write(root.join("assets/info.txt"), "payload").unwrap();
    let manifest = |asset: &str| {
        format!("[project]\nname='demo'\nentry='main.kyna'\n[build]\nassets=['{asset}']\n")
    };
    fs::write(root.join("kyna.toml"), manifest("assets/info.txt")).unwrap();
    successful(ky(&root, &["build", "--bundle", "../output"]));
    let bundle = temp.path().join("output");
    assert!(bundle
        .join(format!("bin/application{}", std::env::consts::EXE_SUFFIX))
        .is_file());
    assert!(bundle.join("SHA256SUMS").is_file());
    assert!(!bundle.join("bin/ky").exists());
    let result = if cfg!(windows) {
        Command::new("cmd")
            .args(["/c"])
            .arg(bundle.join("run.cmd"))
            .output()
            .unwrap()
    } else {
        Command::new(bundle.join("run")).output().unwrap()
    };
    assert_eq!(successful(result), "payload\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(bundle.join("SHA256SUMS"), root.join("external")).unwrap();
    let invalid = [
        "../outside",
        "missing",
        #[cfg(unix)]
        "external",
    ];
    for asset in invalid {
        fs::write(root.join("kyna.toml"), manifest(asset)).unwrap();
        let rejected = ky(&root, &["build", "--bundle", "../bad", "--json"]);
        assert_eq!(rejected.status.code(), Some(2));
        let data: serde_json::Value = serde_json::from_slice(&rejected.stderr).unwrap();
        assert_eq!(data["diagnostics"][0]["code"], "KBUILD1002");
        assert!(!temp.path().join("bad").exists());
    }
}

#[test]
fn include_resolves_module_search_paths_and_reports_missing_names() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("sdk")).unwrap();
    fs::write(
        root.join("sdk/tools.kyna"),
        "export fn twice(n:int):int {return n*2;}",
    )
    .unwrap();
    fs::write(
        root.join("main.ky"),
        "include os; include tools; print(os.name()==osName(),tools.twice(21));",
    )
    .unwrap();
    let args = ["run", "main.ky", "--module-path", "sdk"];
    assert_eq!(successful(ky(root, &args)).trim(), "true 42");
    let ast = successful(ky(root, &["ast", "main.ky", "--module-path", "sdk"]));
    assert!(ast.contains("(include tools "));
    let failed = ky(root, &["check", "main.ky", "--json"]);
    assert!(!failed.status.success());
    let data: serde_json::Value = serde_json::from_slice(&failed.stderr).unwrap();
    let diagnostic = &data["diagnostics"][0];
    assert_eq!(diagnostic["code"], "K4001");
    assert_eq!(diagnostic["range"]["start"]["column"], 21);
}
