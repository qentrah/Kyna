use std::{fs, process::Command};

const REQUEST: &str = "fn request(): void { route = 2.0; }";

#[test]
fn ambiguous_bare_write_reports_both_names() {
    for decl in [
        "var route = 0.0;",
        "route = 0.0;",
        "route:float = 0.0;",
        "const route = 0.0;",
    ] {
        let source = format!("{REQUEST}\n{decl}\nfn test(): float {{ request(); return route; }}");
        let d = kyna_sdk::check_detailed(&source).unwrap_err();
        assert_eq!(d.code, "KSEM1105");
        assert_eq!(&source[d.start..d.end], "route");
        assert_eq!(d.start, source.find("route").unwrap());
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("main.ky"), &source).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(dir.path())
            .args(["check", "main.ky", "--json"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let report: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
        let diag = &report["diagnostics"][0];
        assert_eq!(diag["code"], "KSEM1105");
        let start = REQUEST.len() + 1 + decl.find("route").unwrap();
        assert_eq!(
            diag["labels"][0]["range"]["bytes"],
            serde_json::json!({"start":start,"end":start+5})
        );
    }
}

#[test]
fn module_writes_and_explicit_locals_have_distinct_effects() {
    let dir = tempfile::tempdir().unwrap();
    let source = r#"fn local():float {var route=5.0; return route;}
fn annotated():float {route:float=6.0;return route;}
var route=0.0;
fn request():void {route=2.0;}
print(local(),annotated(),route);
request();
print(route);"#;
    fs::write(dir.path().join("main.ky"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(dir.path())
        .args(["run", "main.ky"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "5 6 0\n2");
}

#[test]
fn implicit_locals_do_not_conflict_across_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("other.ky"), format!("export {REQUEST}")).unwrap();
    fs::write(
        dir.path().join("main.ky"),
        "import { request } from \"./other.ky\"; var route = 0.0; request();",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(dir.path())
        .args(["check", "main.ky"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn repl_preserves_history_locations_and_recovers() {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "const first=1;\n{REQUEST}\nvar route=0.0;\nprint(first+9);\n:quit"
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(error.contains("<repl history>:2:22:"), "{out:?}");
    assert!(error.contains("1:5: binding initialized here"), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("10"),
        "{out:?}"
    );
}

#[test]
fn linked_diagnostic_uses_source_names_and_locations() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("routes.ky"),
        format!("export {REQUEST}\nvar route=0.0;"),
    )
    .unwrap();
    fs::write(
        dir.path().join("main.ky"),
        "import { request } from \"./routes.ky\"; request();",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(dir.path())
        .args(["check", "main.ky", "--json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    let d = &report["diagnostics"][0];
    assert_eq!(d["code"], "KSEM1105");
    assert!(!d["message"].as_str().unwrap().contains("__ky_module"));
    assert!(d["file"].as_str().unwrap().ends_with("routes.ky"));
    assert_eq!(
        d["range"]["start"],
        serde_json::json!({"line":1,"column":29})
    );
    assert_eq!(
        d["labels"][0]["range"]["start"],
        serde_json::json!({"line":2,"column":5})
    );
}
