use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const RECURSIVE: &str = include_str!("../../../examples/language/recursive_functions.kyna");
const MANIFEST: &str = include_str!("../../../templates/minimal/kyna.toml");

#[test]
fn subcommand_help_works_without_a_project() {
    let root = tempfile::tempdir().unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(root.path())
            .args(args)
            .output()
            .unwrap()
    };
    fs::write(root.path().join("unformatted.ky"), "const value=1;").unwrap();

    let global = invoke(&["--help"]);
    assert_eq!(global.status.code(), Some(0));
    assert!(global.stderr.is_empty(), "{global:?}");
    assert_eq!(invoke(&["-h"]).stdout, global.stdout);
    let global_usage = String::from_utf8(global.stdout).unwrap();
    assert!(global_usage.starts_with("Usage: ky check"));
    assert!(global_usage.contains("\n       ky build "));
    assert!(global_usage.contains("\n       ky fmt "));

    for (command, options) in [
        (
            "check",
            &[
                "--source-name",
                "--source-overlay",
                "--module-path",
                "--diagnostic-format",
            ][..],
        ),
        (
            "build",
            &["-o, --output", "--bundle", "--gui-project", "--module-path"],
        ),
        ("fmt", &["--check", "-q, --quiet"]),
    ] {
        for args in [
            vec![command, "--help"],
            vec![command, "-h"],
            vec![command, "--help", "missing.ky"],
            vec![command, "missing.ky", "--help"],
            vec![command, "unformatted.ky", "--help"],
        ] {
            let help = invoke(&args);
            assert_eq!(help.status.code(), Some(0), "{args:?}: {help:?}");
            assert!(help.stderr.is_empty(), "{args:?}: {help:?}");
            let usage = String::from_utf8(help.stdout).unwrap();
            assert!(usage.starts_with(&format!("Usage: ky {command} ")));
            for option in options {
                assert!(usage.contains(option), "{option} missing from {usage}");
            }
        }
    }

    assert_eq!(
        fs::read_to_string(root.path().join("unformatted.ky")).unwrap(),
        "const value=1;"
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn subcommand_help_preserves_errors_and_path_arguments() {
    let root = tempfile::tempdir().unwrap();
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(root.path())
            .args(args)
            .output()
            .unwrap()
    };
    for command in ["check", "build", "fmt"] {
        for (argument, diagnostic) in [
            ("missing.ky", "missing.ky:"),
            (
                "--unknown",
                if command == "fmt" {
                    "--unknown:"
                } else {
                    "unknown option --unknown"
                },
            ),
        ] {
            let result = invoke(&[command, argument]);
            assert_eq!(result.status.code(), Some(1), "{result:?}");
            assert!(result.stdout.is_empty(), "{result:?}");
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(stderr.starts_with(diagnostic), "{stderr}");
        }
    }
    for command in ["check", "build"] {
        let result = invoke(&[command]);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty(), "{result:?}");
        assert_eq!(
            String::from_utf8(result.stderr).unwrap().trim_end(),
            "supply a source file or run inside a project with kyna.toml"
        );
    }

    fs::write(root.path().join("valid.ky"), "const value = 1;\n").unwrap();
    let check = invoke(&["check", "valid.ky", "--metrics-file", "--help"]);
    assert_eq!(check.status.code(), Some(0), "{check:?}");
    assert!(check.stdout.is_empty(), "{check:?}");
    assert!(root.path().join("--help").is_file());
    fs::write(root.path().join("--help"), "const value=1;").unwrap();
    let fmt = invoke(&["fmt", "./--help"]);
    assert_eq!(fmt.status.code(), Some(0), "{fmt:?}");
    assert_eq!(
        fs::read_to_string(root.path().join("--help")).unwrap(),
        "const value = 1;\n"
    );
}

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

fn check_stdin_json(source: &str) -> std::process::Output {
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
    process.wait_with_output().unwrap()
}

#[test]
fn check_stdin_reports_duplicate_match_literal_values() {
    for (first, duplicate) in [
        ("1", "1"),
        ("-1", "-1"),
        ("-01", "- 1"),
        ("-1.25", "-1.250"),
        ("-2.0", "-2"),
        ("0", "-0.0"),
        ("-9223372036854775808", "-9223372036854775808.0"),
    ] {
        let source = format!(
            "print(match ({first}) {{\n    {first} => 1;\n    {duplicate} => 2;\n    _ => 3;\n}});"
        );
        let output = check_stdin_json(&source);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = payload["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{payload}");
        let error = &diagnostics[0];
        assert_eq!(error["code"], "KSEM1403");
        assert_eq!(error["message"], "duplicate literal match pattern");
        let start = source.rfind(duplicate).unwrap();
        assert_eq!(
            error["range"],
            serde_json::json!({
                "bytes": {"start": start, "end": start + duplicate.len()},
                "start": {"line": 3, "column": 5},
                "end": {"line": 3, "column": 5 + duplicate.len()},
            })
        );
    }
}

#[test]
fn check_stdin_accepts_distinct_negative_match_patterns() {
    let output = check_stdin_json(
        "print(match (-2) { -1 => 1; -2 => 2; _ => 3; });\n\
         print(match (-1.26) { -1.25 => 1; -1.26 => 2; _ => 3; });\n\
         print(match (-9007199254740993) { -9007199254740992.0 => 1; -9007199254740993 => 2; _ => 3; });\n\
         print(match (-1) { -1 => 1; 0 - 1 => 2; _ => 3; });",
    );
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn check_stdin_reports_redundant_boolean_match_wildcard() {
    for (first, second) in [("true", "false"), ("false", "true")] {
        let source = format!(
            "fn f(b: bool): int {{ return match (b) {{\n    {first} => 1;\n    {second} => 2;\n    _ => \"dead\";\n}}; }}"
        );
        let output = check_stdin_json(&source);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = payload["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{payload}");
        let error = &diagnostics[0];
        assert_eq!(error["code"], "KSEM1402");
        assert_eq!(
            error["message"],
            "match wildcard is unreachable after both boolean literals"
        );
        let start = source.find('_').unwrap();
        assert_eq!(
            error["range"],
            serde_json::json!({
                "bytes": {"start": start, "end": start + 1},
                "start": {"line": 4, "column": 5},
                "end": {"line": 4, "column": 6},
            })
        );
    }
}

#[test]
fn check_stdin_accepts_exhaustive_boolean_matches_and_reachable_wildcards() {
    let output = check_stdin_json(
        "fn forward(b: bool): int { return match (b) { true => 1; false => 2; }; }\n\
         fn reverse(b: bool): int { return match (b) { false => 2; true => 1; }; }\n\
         fn partial(b: bool): int { return match (b) { true => 1; _ => 2; }; }\n\
         fn dynamic(b: any): str { return match (b) { true => \"yes\"; false => \"no\"; _ => \"other\"; }; }\n\
         fn dynamic_reverse(b: any): str { return match (b) { false => \"no\"; true => \"yes\"; _ => \"other\"; }; }",
    );
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn check_stdin_rejects_method_only_field_modifiers() {
    for (source, modifier) in [
        ("class User { override name: str; }", "override"),
        ("class Other { abstract name: str; }", "abstract"),
        (
            "abstract class Other { public static abstract override name: str; }",
            "abstract",
        ),
    ] {
        let output = check_stdin_json(source);
        assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = payload["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{payload}");
        let start = source.rfind(modifier).unwrap();
        let end = start + modifier.len();
        let error = &diagnostics[0];
        assert_eq!(error["severity"], "error");
        assert_eq!(
            error["message"],
            format!("`{modifier}` cannot be applied to a class field")
        );
        assert_eq!(
            error["range"],
            serde_json::json!({
                "bytes": {"start": start, "end": end},
                "start": {"line": 1, "column": start + 1},
                "end": {"line": 1, "column": end + 1},
            })
        );
    }

    let valid = check_stdin_json(
        r#"
abstract class Base {
    public static title: str = "Users";
    protected static count: int = 0;
    static private enabled: bool = true;
    static limit: int = 10;
    name: str;
    public abstract fn label(): str;
}
class User extends Base {
    public override fn label(): str { return Base.title; }
}
"#,
    );
    assert_eq!(valid.status.code(), Some(0), "{valid:?}");
}

#[test]
fn check_stdin_rejects_conflicting_and_duplicate_visibility() {
    let visibilities = ["public", "private", "protected"];
    for (member, usage) in [
        ("x: int;", "fn read(c: C): int { return c.x; }"),
        ("fn x(): int { return 1; }", ""),
        ("init(): void {}", ""),
    ] {
        for first in visibilities {
            for second in visibilities {
                let prefix = format!("class C {{\n    {first}\n    ");
                let source = format!("{prefix}{second} {member}\n}}\n{usage}");
                let output = check_stdin_json(&source);
                assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
                assert!(output.stdout.is_empty(), "{output:?}");
                let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
                let diagnostics = payload["diagnostics"].as_array().unwrap();
                assert_eq!(diagnostics.len(), 1, "{payload}");
                let error = &diagnostics[0];
                let kind = if first == second {
                    "duplicate"
                } else {
                    "conflicting"
                };
                assert_eq!(error["severity"], "error");
                assert_eq!(
                    error["message"],
                    format!(
                        "{kind} visibility modifier `{second}` (first modifier `{first}` at column 5, one line above)"
                    )
                );
                assert_eq!(
                    error["range"],
                    serde_json::json!({
                        "bytes": {"start": prefix.len(), "end": prefix.len() + second.len()},
                        "start": {"line": 3, "column": 5},
                        "end": {"line": 3, "column": 5 + second.len()},
                    })
                );
            }
        }
    }
}

#[test]
fn check_stdin_accepts_visibility_with_other_class_member_modifiers() {
    let output = check_stdin_json(
        r#"
abstract class Base {
    protected static count: int = 0;
    static private enabled: bool = true;
    public abstract fn value(): int;
}
class C extends Base {
    public init(): void {}
    override public fn value(): int { return 1; }
    public static fn label(): str { return "C"; }
    final protected fn internal(): int { return 2; }
}
const c = new C();
print(c.value(), C.label());
"#,
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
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
