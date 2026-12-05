use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const RECURSIVE: &str = include_str!("../../../examples/language/recursive_functions.kyna");
const MANIFEST: &str = include_str!("../../../templates/minimal/kyna.toml");

#[test]
fn project_from_subdirectory_and_bare_file_run_the_same_entry() {
    let root = tempfile::tempdir().unwrap();
    let src = root.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(root.path().join("kyna.toml"), MANIFEST).unwrap();
    let entry = src.join("main.kyna");
    fs::write(&entry, RECURSIVE).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let exe = src.join(format!("application{}", std::env::consts::EXE_SUFFIX));
    let build = Command::new(cli)
        .current_dir(&src)
        .args(["build", "--output"])
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for mut cmd in [
        Command::new(&exe),
        {
            let mut command = Command::new(cli);
            command.arg(&entry);
            command
        },
        {
            let mut command = Command::new(cli);
            command.current_dir(&src).arg("run");
            command
        },
    ] {
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8(result.stdout)
                .unwrap()
                .lines()
                .collect::<Vec<_>>(),
            ["factorial(6) 720", "fibonacci(10) 55"]
        );
    }
}

#[test]
fn check_stdin_matches_the_editor_json_contract() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("unsaved.ky");
    let overlay = temp.path().join("sources.toml");
    let source = "# π\nconst value = missing;";
    fs::write(
        &overlay,
        format!(
            "[[source]]\npath = {}\ncontent = {}\n",
            serde_json::json!(file),
            serde_json::json!(source)
        ),
    )
    .unwrap();
    let mut process = Command::new(env!("CARGO_BIN_EXE_ky"))
        .args(["check", "-", "--source-name"])
        .arg(&file)
        .args([
            "--diagnostic-format",
            "json",
            "--no-color",
            "--source-overlay",
        ])
        .arg(overlay)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = process.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(payload["schema"], "kyna.diagnostic/v1");
    let error = &payload["diagnostics"][0];
    assert_eq!(error["file"].as_str().map(Path::new), Some(file.as_path()));
    assert_eq!(error["severity"], "error");
    let start = source.find("missing").unwrap();
    assert_eq!(
        error["range"]["bytes"],
        serde_json::json!({"start": start, "end": start+7})
    );
    assert_eq!(
        error["range"]["start"],
        serde_json::json!({"line": 2, "column": 15})
    );
}

#[test]
fn check_stdin_reports_duplicate_active_loop_label() {
    let source = "outer: loop {\n    outer: loop { break; }\n    break;\n}\n";
    let mut process = Command::new(env!("CARGO_BIN_EXE_ky"))
        .args(["check", "-", "--diagnostic-format", "json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = process.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(payload["schema"], "kyna.diagnostic/v1");
    let diagnostics = payload["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{payload}");
    let error = &diagnostics[0];
    assert_eq!(error["code"], "KSEM1303");
    assert_eq!(error["severity"], "error");
    assert_eq!(error["message"], "loop label already active");
    let start = source.rfind("outer").unwrap();
    assert_eq!(
        error["range"],
        serde_json::json!({
            "bytes": {"start": start, "end": start + "outer".len()},
            "start": {"line": 2, "column": 5},
            "end": {"line": 2, "column": 10},
        })
    );
}

#[test]
fn modules_resolve_aliases_visibility_cycles_and_single_initialization() {
    let root = tempfile::tempdir().unwrap();
    let write = |name: &str, code: &str| fs::write(root.path().join(name), code).unwrap();
    write(
        "common.ky",
        "print(7); export const answer = 42; const secret = 99;",
    );
    write(
        "left.ky",
        "import { answer as value } from \"./common\"; export const left = value;",
    );
    write(
        "right.ky",
        "import * as common from \"./common.ky\"; export const right = common.answer;",
    );
    write(
        "main.ky",
        "import { left } from \"./left.ky\"; import \"./right.ky\" as ns; print(left,ns.right);",
    );
    let cli = env!("CARGO_BIN_EXE_ky");
    let invoke = |command: &str| {
        Command::new(cli)
            .current_dir(root.path())
            .args([command, "main.ky"])
            .output()
            .unwrap()
    };
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, b"7\n42 42\n");
    write("main.ky", "import { secret } from \"./common.ky\";");
    assert!(String::from_utf8(invoke("check").stderr)
        .unwrap()
        .contains("does not export"));
    write("main.ky", "import * as left from \"./left.ky\";");
    write("left.ky", "import * as main from \"./main.ky\";");
    assert!(String::from_utf8(invoke("check").stderr)
        .unwrap()
        .contains("module import cycle"));
}
