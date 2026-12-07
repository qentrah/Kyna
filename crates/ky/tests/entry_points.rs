use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const RECURSIVE: &str = include_str!("../../../examples/language/recursive_functions.kyna");
const MANIFEST: &str = include_str!("../../../templates/minimal/kyna.toml");

#[test]
fn numeric_byte_boundary_example_checks_and_runs() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("numeric_byte_boundaries.kyna");
    fs::write(
        &source,
        include_str!("../../../examples/language/numeric_byte_boundaries.kyna"),
    )
    .unwrap();
    let invoke = |command| {
        let result = Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(root.path())
            .arg(command)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        result.stdout
    };

    invoke("check");
    assert_eq!(
        String::from_utf8(invoke("run"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "largest byte 255",
            "above largest byte rejected",
            "negative to unsigned rejected",
            "UTF-8 round trip é🙂",
        ]
    );
    assert_eq!(
        fs::read(root.path().join("numeric-byte-boundaries.txt")).unwrap(),
        [0xc3, 0xa9, 0xf0, 0x9f, 0x99, 0x82]
    );
}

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
    check_stdin(source, "json")
}

fn check_stdin(source: &str, format: &str) -> std::process::Output {
    let mut process = Command::new(env!("CARGO_BIN_EXE_ky"))
        .args(["check", "-", "--diagnostic-format", format])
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
fn typed_collection_example_checks_and_runs() {
    let source = include_str!("../../../examples/language/typed_collections.kyna");
    let checked = check_stdin_json(source);
    assert!(checked.status.success(), "{checked:?}");

    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("typed_collections.kyna");
    fs::write(&file, source).unwrap();
    let native = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&file)
        .output()
        .unwrap();
    assert!(native.status.success(), "{native:?}");
    let stdout = String::from_utf8(native.stdout).unwrap();
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [
            "vector 1 5 3",
            "list 3 15 30 99",
            "dictionary 1 1 2 2",
            "set true false true 1",
            "return a 2",
        ]
    );

    for invalid in [r#"scores[0] = "fifteen";"#, r#"result.next = "two";"#] {
        let rejected = check_stdin_json(&format!("{source}\n{invalid}"));
        assert_eq!(rejected.status.code(), Some(1), "{rejected:?}");
        let payload: serde_json::Value = serde_json::from_slice(&rejected.stderr).unwrap();
        let diagnostics = payload["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{payload}");
        assert_eq!(diagnostics[0]["code"], "KSEM1505");
        assert_eq!(diagnostics[0]["message"], "expected int, found str");
    }
}

#[test]
fn search_and_traversal_example_checks_and_runs() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("search_and_traversal.kyna");
    fs::write(
        &source,
        include_str!("../../../examples/language/search_and_traversal.kyna"),
    )
    .unwrap();
    let invoke = |command| {
        let result = Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(root.path())
            .arg(command)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        result.stdout
    };

    invoke("check");
    assert_eq!(
        String::from_utf8(invoke("run"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "linear hit first",
            "linear misses null null",
            "linear input first other second",
            "binary hits 0 1 4",
            "binary misses -1 -1 -1 -1",
            "binary singleton 0 -1",
            "binary descending 2",
            "binary input [1,3,3,7,9]",
            "preorder [\"root\",\"repeat\",\"leaf\",\"repeat\",\"second root\"]",
            "preorder empty []",
            "tree unchanged true",
        ]
    );
}

#[test]
fn check_stdin_reports_typed_array_literal_elements() {
    for (source, literal, line, message) in [
        (
            r#"var scores: array<int> = ["x"];"#,
            r#""x""#,
            1,
            "scores[0]: expected int, found str",
        ),
        (
            "intf Team { scores: array<int>; }\nvar teams: array<Team> = [{scores: [\"oops\"]}];",
            r#""oops""#,
            2,
            "teams[0].scores[0]: expected int, found str",
        ),
        (
            "intf Team { scores: array<int>; }\nconst teams: array<Team> = [\"Robins\"];",
            r#""Robins""#,
            2,
            "teams[0]: expected Team, found str",
        ),
        (
            r#"var grid: array<array<int>> = [[1], [2, ("bad")]];"#,
            r#""bad""#,
            1,
            "grid[1][1]: expected int, found str",
        ),
        (
            "var scores: array<int> = [];\nscores = [1, \"bad\"];",
            r#""bad""#,
            2,
            "scores[1]: expected int, found str",
        ),
    ] {
        let start = source.find(literal).unwrap();
        let column = source[..start].rsplit('\n').next().unwrap().len() + 1;

        let output = check_stdin(source, "text");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("<stdin>:{line}:{column}: {message}\n")
        );

        let output = check_stdin_json(source);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = payload["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{payload}");
        let error = &diagnostics[0];
        assert_eq!(error["code"], "KSEM1505");
        assert_eq!(error["message"], message);
        assert_eq!(
            error["range"],
            serde_json::json!({
                "bytes": {"start": start, "end": start + literal.len()},
                "start": {"line": line, "column": column},
                "end": {"line": line, "column": column + literal.len()},
            })
        );
    }
}

#[test]
fn check_stdin_preserves_other_literal_and_array_checks() {
    let valid = r#"
        intf Team { scores: array<int>; }
        var teams: array<Team> = [{scores: [1, 2]}];
        var empty: array<int> = [];
        var mixed: array = [1, "two"];
    "#;
    let output = check_stdin_json(valid);
    assert!(output.status.success(), "{output:?}");

    for (source, code, message) in [
        (
            "intf Team { scores: array<int>; }\nvar team: Team = {};",
            "KSEM1506",
            "object does not satisfy interface field requirements",
        ),
        (
            r#"var words: array<str> = ["x"]; var scores: array<int> = words;"#,
            "KSEM1505",
            "expected array, found array",
        ),
        (
            r#"var scores: array<int> = []; scores[0] = "x";"#,
            "KSEM1505",
            "expected int, found str",
        ),
    ] {
        let output = check_stdin_json(source);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let error = &payload["diagnostics"][0];
        assert_eq!(error["code"], code);
        assert_eq!(error["message"], message);
    }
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
fn match_expression_patterns_run_in_source_order_in_native_and_repl() {
    let source = r#"
fn trace(label: str, value: int): int {
    print(label);
    return value;
}

fn label(value: int): int {
    return match (trace("subject", value)) {
        0 => 10;
        1 + 1 => 20;
        trace("first pattern", 3) => trace("first result", 30);
        trace("second pattern", 4) => trace("second result", 40);
        _ => trace("fallback", 50);
    };
}

print(label(0));
print(label(2));
print(label(3));
print(label(4));
print(label(5));
"#;
    let check = check_stdin_json(source);
    assert!(check.status.success(), "{check:?}");

    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("match-expressions.ky");
    fs::write(&file, source).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let native = Command::new(cli).arg(&file).output().unwrap();
    assert!(native.status.success(), "{native:?}");
    let expected = [
        "subject",
        "10",
        "subject",
        "20",
        "subject",
        "first pattern",
        "first result",
        "30",
        "subject",
        "first pattern",
        "second pattern",
        "second result",
        "40",
        "subject",
        "first pattern",
        "second pattern",
        "fallback",
        "50",
    ];
    assert_eq!(
        String::from_utf8(native.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        expected
    );

    let mut repl = Command::new(cli)
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let submission = source.replace('\n', " ");
    writeln!(repl.stdin.take().unwrap(), "{submission}\n:quit").unwrap();
    let output = repl.wait_with_output().unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, transcript) = stdout.split_once('\n').unwrap();
    let results = transcript
        .strip_prefix(">> ")
        .and_then(|text| text.strip_suffix(">> "))
        .unwrap();
    assert_eq!(results.lines().collect::<Vec<_>>(), expected);
}

#[test]
fn check_collection_callback_types() {
    let declarations = r#"
fn wrongElement(value: str): bool { return true; }
fn wrongIndex(value: int, position: str): int { return value; }
fn wrongPredicate(value: int): int { return value; }
fn noValue(value: int): void {}
fn keep(value: int): bool { return true; }
fn stringify(value: int): str { return toString(value); }
fn wrongAccumulator(total: int, value: int): str { return ""; }
fn fold(total: str, value: int): str { return total + toString(value); }
fn wrongFoldElement(total: int, value: str): int { return total; }
fn wrongFoldIndex(total: int, value: int, index: str): int { return total; }
fn wrongComparator(left: int, right: str): bool { return true; }
fn wrongRow(row: array<str>): bool { return true; }
var xs: array<int> = [1, 2];
var rows: array<array<int>> = [[1], [2]];
"#;
    for (statement, token, message) in [
        (
            "filter(xs, wrongElement);",
            "wrongElement",
            "argument 1 receives int",
        ),
        (
            "xs.map(wrongIndex);",
            "wrongIndex",
            "argument 2 receives int",
        ),
        (
            "xs.filter(wrongPredicate);",
            "wrongPredicate",
            "must return bool",
        ),
        ("map(xs, noValue);", "noValue", "must return a value"),
        ("map(xs, 42);", "42", "must be callable"),
        (
            "xs.reduce(keep, 0);",
            "keep",
            "must accept 2 or 3 arguments",
        ),
        ("reduce(xs, fold, 0);", "fold", "argument 1 receives int"),
        (
            "reduce(xs, wrongFoldElement, 0);",
            "wrongFoldElement",
            "argument 2 receives int",
        ),
        (
            "xs.reduce(wrongFoldIndex, 0);",
            "wrongFoldIndex",
            "argument 3 receives int",
        ),
        (
            "reduce(xs, wrongAccumulator, 0);",
            "wrongAccumulator",
            "must return int",
        ),
        ("sort(xs, keep);", "keep", "must accept 2 arguments"),
        (
            "collections.sort(xs, wrongComparator);",
            "wrongComparator",
            "argument 2 receives int",
        ),
        ("filter(rows, wrongRow);", "wrongRow", "receives array<int>"),
    ] {
        let source = format!("{declarations}{statement}");
        let start = declarations.len() + statement.rfind(token).unwrap();
        let output = check_stdin_json(&source);
        assert_eq!(output.status.code(), Some(1), "{statement}: {output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostic = &payload["diagnostics"][0];
        assert_eq!(diagnostic["code"], "KSEM1205", "{statement}");
        assert!(
            diagnostic["message"].as_str().unwrap().contains(message),
            "{diagnostic}"
        );
        assert_eq!(
            diagnostic["range"]["bytes"],
            serde_json::json!({"start": start, "end": start + token.len()}),
        );
    }
    for (ty, result) in [
        ("str", "filter(xs, keep)[0]"),
        ("str", "xs.filter(keep)[0]"),
        ("int", "map(xs, stringify)[0]"),
        ("int", "xs.map(stringify)[0]"),
        ("int", "reduce(xs, fold, \"\")"),
        ("int", "xs.reduce(fold, \"\")"),
        ("str", "sort(xs)[0]"),
        ("str", "bubbleSort(xs)[0]"),
    ] {
        let output = check_stdin_json(&format!("{declarations}var bad: {ty} = {result};"));
        assert_eq!(output.status.code(), Some(1), "{result}: {output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(payload["diagnostics"][0]["code"], "KSEM1505", "{result}");
    }
}

#[test]
fn collection_callbacks_preserve_types_in_native_and_repl() {
    let source = r#"
intf Item { n: int; }
fn label(value: int, index: int): str { return toString(value) + toString(index); }
fn keepItem(value: Item, index: int): bool { return value.n > index; }
fn itemValue(value: Item): int { return value.n; }
fn keepRow(row: array<int>): bool { return row[0] > 1; }
fn rowValue(row: array<int>): int { return row[0]; }
fn afterRow(a: array<int>, b: array<int>): int {
    if (a[0] > b[0]) { return 1; }
    return 0;
}
fn afterItem(a: Item, b: Item): bool { return a.n > b.n; }
fn sumRow(total: int, row: array<int>, index: int): int { return total + row[0] + index; }
fn sumItem(total: Item, item: Item): Item { return { n: total.n + item.n }; }
fn dynamicPredicate(value: int): any { return 7; }
fn dynamicFold(total: int, value: int): any { return ""; }
fn makeSuffix(suffix: str): fn(str, int): str {
    fn append(total: str, value: int): str { return total + toString(value) + suffix; }
    return append;
}
const xs = [3, 1, 2];
const items: array<Item> = [{n: 2}, {n: 1}];
const rows: array<array<int>> = [[3], [1], [2]];
const empty: array<int> = [];
const seed: Item = {n: 10};
const labels: array<str> = map(xs, label);
const methodLabels: array<str> = xs.map(label);
const filtered: array<Item> = filter(items, keepItem);
const methodFiltered: array<Item> = items.filter(keepItem);
const selectedRows: array<array<int>> = rows.filter(keepRow);
const mappedRows: array<int> = map(rows, rowValue);
const mappedItems: array<int> = items.map(itemValue);
const ordered: array<int> = sort(xs);
const orderedRows: array<array<int>> = sort(rows, afterRow);
const orderedItems: array<Item> = collections.sort(items, afterItem);
const reduced: str = reduce(xs, makeSuffix("!"), "");
const methodReduced: str = xs.reduce(makeSuffix("?"), "");
const total: int = rows.reduce(sumRow, 10);
const totalItem: Item = reduce(items, sumItem, seed);
const emptyLabels: array<str> = empty.map(label);
const emptyItems: array<Item> = [];
const emptyFiltered: array<Item> = filter(emptyItems, keepItem);
const emptyOrdered: array<Item> = bubbleSort(emptyItems, afterItem);
const emptyReduced: str = reduce(empty, makeSuffix("!"), "seed");
const emptyItem: Item = emptyItems.reduce(sumItem, seed);
print(labels, methodLabels);
print(filtered[0].n, methodFiltered[0].n, selectedRows[1][0], mappedRows, mappedItems);
print(ordered, orderedRows[0][0], orderedItems[0].n, xs[0], rows[0][0], items[0].n);
print(reduced, methodReduced, total, totalItem.n);
print(emptyLabels, emptyFiltered, emptyOrdered, emptyReduced, emptyItem.n);
try { filter(xs, dynamicPredicate); } catch (failure) { print(failure.code); }
try { reduce([1], dynamicFold, 0); } catch (failure) { print(failure.code); }
"#;
    let checked = check_stdin_json(source);
    assert!(checked.status.success(), "{checked:?}");

    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("collection-callbacks.ky");
    fs::write(&file, source).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let native = Command::new(cli).arg(&file).output().unwrap();
    assert!(
        native.status.success() && native.stderr.is_empty(),
        "{native:?}"
    );
    let stdout = String::from_utf8(native.stdout).unwrap();
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        [
            "[30, 11, 22] [30, 11, 22]",
            "2 2 2 [3, 1, 2] [2, 1]",
            "[1, 2, 3] 1 1 3 3 2",
            "3!1!2! 3?1?2? 19 13",
            "[] [] [] seed 10",
            "KRT2200",
            "KRT2200",
        ]
    );
    let mut repl = Command::new(cli)
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let submission = source.replace('\n', " ");
    writeln!(repl.stdin.take().unwrap(), "{submission}\n:quit").unwrap();
    let output = repl.wait_with_output().unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let transcript = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        transcript.split_once('\n').unwrap().1,
        format!(">> {stdout}>> ")
    );
}

#[test]
fn sorting_is_stable_and_nonmutating_in_native_and_repl() {
    let source = concat!(
        include_str!("../../../examples/standard_library/sorting.kyna"),
        r#"
const copy = sort(numbers);
copy[0] = 9;
print("separate array", numbers[0], copy[0]);
print("strings", bubbleSort(["z", "a", "é"]));
print("empty", len(sort([])));
const numeric = sort([math.sqrt(-1.0), 3, 1.5, 1]);
print("numeric", numeric[0], numeric[1], numeric[2], numeric[3] == numeric[3]);
const mixed = [2, "b", 1];
try { sort(mixed); } catch (failure) { print("mixed", failure.code); }
print("input mixed", mixed);
try { sort([true]); } catch (failure) { print("singleton", failure.code); }
"#
    );
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("sorting.ky");
    fs::write(&file, source).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let native = Command::new(cli).arg(&file).output().unwrap();
    assert!(
        native.status.success() && native.stderr.is_empty(),
        "{native:?}"
    );
    let expected = [
        "ascending [1, 1, 2, 3]",
        "descending [3, 2, 1, 1]",
        "input numbers [3, 1, 2, 1]",
        "by price pencil eraser folder notebook",
        "input products notebook pencil eraser folder",
        "separate array 3 9",
        "strings [a, z, é]",
        "empty 0",
        "numeric 1 1.5 3 false",
        "mixed KCOL1007",
        "input mixed [2, b, 1]",
        "singleton KCOL1007",
    ];
    let native_stdout = String::from_utf8(native.stdout).unwrap();
    assert_eq!(native_stdout.lines().collect::<Vec<_>>(), expected);

    let mut repl = Command::new(cli)
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let submission = source.replace('\n', " ");
    writeln!(repl.stdin.take().unwrap(), "{submission}\n:quit").unwrap();
    let output = repl.wait_with_output().unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, transcript) = stdout.split_once('\n').unwrap();
    assert_eq!(transcript, format!(">> {native_stdout}>> "));
}

#[test]
fn check_stdin_limits_match_analysis_to_literal_patterns() {
    let output = check_stdin_json(
        "fn candidate(): int { return 2; }\n\
         print(match (2) { 2 => 1; 1 + 1 => 2; candidate() => 3; _ => 4; });",
    );
    assert!(output.status.success(), "{output:?}");

    for pattern in ["!true", "candidate()"] {
        let source = format!(
            "fn candidate(): bool {{ return false; }}\n\
             print(match (false) {{ true => 1; {pattern} => 2; }});"
        );
        let output = check_stdin_json(&source);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(report["diagnostics"][0]["code"], "KSEM1401", "{report}");
    }

    let output = check_stdin_json(
        "fn candidate(): str { return \"two\"; }\n\
         print(match (2) { candidate() => 1; _ => 0; });",
    );
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(report["diagnostics"][0]["code"], "KSEM1404", "{report}");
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
fn class_member_visibility_allows_access_in_scope() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("visibility.kyna");
    fs::write(
        &source,
        r#"
class Counter {
    public p: int;
    pub: int = 2;
    private increment: int = 3;
    protected bonus: int = 4;

    protected init(value: int): void { self.p = value; }
    fn subtotal(): int { return self.p + self.pub + self.increment; }
    protected fn extra(): int { return self.bonus; }
    public fn total(): int { return self.subtotal() + self.extra(); }
}
class Child extends Counter {
    public init(value: int): void {
        const counter = new Counter(value);
        self.p = counter.p;
    }
    public override fn total(): int { return super.total() + self.bonus + self.extra(); }
}
class Factory {
    init(): void {}
    public static fn make(): Factory { return new Factory(); }
    public fn p(): str { return self.pub(); }
    private fn pub(): str { return "factory"; }
}
const child = new Child(1);
const factory = Factory.make();
print(child.p, child.total(), factory.p());
"#,
    )
    .unwrap();
    for command in ["check", "run"] {
        let output = Command::new(env!("CARGO_BIN_EXE_ky"))
            .arg(command)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        if command == "run" {
            assert_eq!(output.stdout, b"1 18 factory\n");
        }
    }
}

#[test]
fn check_stdin_rejects_class_member_access_out_of_scope() {
    let base = r#"
class Base {
    p: int = 1;
    private pub: int = 2;
    protected score: int = 3;
    protected init(): void {}
    fn hidden(): int { return self.p; }
    protected fn extra(): int { return self.score; }
    public fn value(): int { return self.pub + self.hidden() + self.extra(); }
}
"#;
    for (usage, message) in [
        (
            "fn read(b: Base): int { return b.p; }",
            "inaccessible field",
        ),
        (
            "fn read(b: Base): int { return b.score; }",
            "inaccessible field",
        ),
        (
            "fn read(b: Base): int { return b.extra(); }",
            "inaccessible method",
        ),
        ("const b = new Base();", "inaccessible constructor"),
        (
            "class Child extends Base { public fn read(): int { return self.pub; } }",
            "inaccessible field",
        ),
        (
            "class Child extends Base { public fn read(): int { return self.hidden(); } }",
            "inaccessible method",
        ),
        (
            "class Child extends Base { protected override fn value(): int { return 0; } }",
            "override conflicts with inherited method modifiers",
        ),
        (
            "class Factory { init(): void {} } const f = new Factory();",
            "inaccessible constructor",
        ),
        (
            "class Factory { private init(): void {} }
             class Child extends Factory {
                 public static fn make(): Factory { return new Factory(); }
             }",
            "inaccessible constructor",
        ),
    ] {
        let output = check_stdin_json(&format!("{base}{usage}"));
        assert_eq!(output.status.code(), Some(1), "{usage}: {output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = report["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{usage}: {report}");
        assert_eq!(diagnostics[0]["message"], message, "{usage}: {report}");
    }
}

#[test]
fn check_stdin_rejects_proposed_public_member_markers() {
    let base = "class Base { public fn label(): str { return \"Base\"; } }";
    for marker in ["p", "pub"] {
        for (declaration, next_token) in [
            ("name: str;", "name"),
            ("init(): void {}", "init"),
            ("override fn label(): str { return \"Child\"; }", "override"),
        ] {
            let prefix = format!("{base} class Child extends Base {{ {marker} ");
            let source = format!("{prefix}{declaration} }}");
            let output = check_stdin_json(&source);
            assert_eq!(output.status.code(), Some(1), "{source}: {output:?}");
            let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
            let diagnostics = report["diagnostics"].as_array().unwrap();
            assert_eq!(diagnostics.len(), 1, "{source}: {report}");
            assert_eq!(
                diagnostics[0]["message"], "expected ':'",
                "{source}: {report}"
            );
            assert_eq!(
                diagnostics[0]["range"]["bytes"],
                serde_json::json!({
                    "start": prefix.len(),
                    "end": prefix.len() + next_token.len(),
                }),
                "{source}: {report}"
            );
        }
    }
}

#[test]
fn class_exports_are_independent_of_member_visibility() {
    let root = tempfile::tempdir().unwrap();
    let item = root.path().join("item.kyna");
    let main = root.path().join("main.kyna");
    let item_source = include_str!("../../../examples/modules/classes/item.kyna");
    let main_source = include_str!("../../../examples/modules/classes/main.kyna");
    fs::write(&item, item_source).unwrap();
    fs::write(&main, main_source).unwrap();

    let invoke = |command: &str, file: &str, options: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ky"))
            .current_dir(root.path())
            .args([command, file])
            .args(options)
            .output()
            .unwrap()
    };
    let checked = invoke("check", "main.kyna", &[]);
    assert!(checked.status.success(), "{checked:?}");
    let run = invoke("run", "main.kyna", &[]);
    assert!(run.status.success(), "{run:?}");
    assert_eq!(run.stdout, b"Notebook\n");

    let check_error = |file, code, message, line, column| {
        let output = invoke("check", file, &["--diagnostic-format", "json"]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = report["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{report}");
        let error = &diagnostics[0];
        assert_eq!(error["code"], code, "{report}");
        assert_eq!(error["message"], message, "{report}");
        assert_eq!(
            error["range"]["start"],
            serde_json::json!({ "line": line, "column": column }),
            "{report}"
        );
    };

    fs::write(&main, format!("{main_source}print(item.name);\n")).unwrap();
    check_error("main.kyna", "K0000", "inaccessible field", 5, 12);
    fs::write(&main, main_source).unwrap();
    fs::write(&item, item_source.replacen("export class", "class", 1)).unwrap();
    let checked = invoke("check", "item.kyna", &[]);
    assert!(checked.status.success(), "{checked:?}");
    check_error("main.kyna", "K4004", "module does not export 'Item'", 1, 1);
    fs::write(
        &item,
        item_source.replacen("export class", "public class", 1),
    )
    .unwrap();
    check_error("item.kyna", "K0000", "expected an identifier", 1, 1);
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

#[test]
fn check_stdin_rejects_reachable_function_fallthrough() {
    for source in [
        // Issue #48. The first arm exits the switch before reaching its return.
        "fn choose(n: int): int { switch (n) { case 0: { break; return 1; } default: { return 2; } } }",
        "fn choose(n: int): int { switch (n) { case 0: { return 1; } } }",
        "fn choose(n: int): int { while (n > 0) { return 1; } }",
        "fn choose(n: int): int { loop (; n > 0;) { return 1; } }",
        "fn choose(n: int): int { outer: loop { loop { break outer; } return 1; } }",
        "fn choose(n: int): int { outer: loop { switch (n) { case 0: { break outer; } default: { return 2; } } } }",
        "fn choose(n: int): int { loop { try { return 1; } finally { break; } } }",
        "fn choose(n: int): int { loop { try { throw n; } catch (err) { break; } return 1; } }",
        "fn choose(n: int): int { loop { return if (n == 0) { break; 1 } else { 2 }; } }",
        "fn choose(n: int): int { outer: loop (var i = n;; i = if (i == 0) { break; 1 } else { 2 }) { loop { continue outer; } } }",
    ] {
        let output = check_stdin_json(source);
        assert_eq!(output.status.code(), Some(1), "{source}\n{output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostics = payload["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{payload}");
        let error = &diagnostics[0];
        assert_eq!(error["code"], "K0000");
        assert_eq!(error["message"], "function requires a return value on every path");
        assert_eq!(error["range"]["bytes"], serde_json::json!({"start": 3, "end": 9}));
    }
}

#[test]
fn check_stdin_accepts_returning_or_diverging_control_flow() {
    let source = r#"
        fn one(): int { loop { return 1; } }
        fn choose(n: int): int {
            switch (n) {
                case 0: { return 1; }
                default: { return 2; }
            }
        }
        fn afterSwitch(n: int): int {
            switch (n) { case 0: { break; return 1; } default: { return 2; } }
            return 3;
        }
        fn nestedBreak(n: int): int {
            loop {
                loop { break; }
                switch (n) { case 0: { break; } default: { return 2; } }
                return 3;
            }
        }
        fn nestedContinue(n: int): int {
            outer: loop {
                loop {
                    switch (n) { case 0: { continue outer; } default: { return 2; } }
                }
                break;
            }
        }
        fn switchContinue(n: int): int {
            loop { switch (n) { case 0: { continue; } default: { return 2; } } }
        }
        fn diverges(): int { loop { continue; break; } }
        fn cycles(): int { loop {} }
        fn guarded(): int { loop { try { break; } finally { return 1; } } }
        fn divergingCleanup(): int { loop { try { break; } finally { loop {} } } }
        fn unreachableCleanup(): int { loop { try { loop {} } finally { break; } } }
        fn nestedFunction(): int {
            fn inner(): int { loop (;;) { return 1; } }
            return inner();
        }
        class Counter {
            fn count(): int { loop { return 1; } }
        }
    "#;

    let output = check_stdin_json(source);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn first_assignment_runs_in_native_and_repl() {
    let source = r#"count = 1;
fn tick(): int {
    count = count + 1;
    total = count;
    fn add(): void { total = total + 1; }
    add();
    { total: str = "shadow"; print(total); }
    return total;
}
print(tick(), count);
count: loop (i = 0; i < 3; i = i + 1) {
    count = count + 1;
    if (i == 1) { break count; }
}
scores: array<int> = [];
push(scores, count);
scores[0] = 5;
print(scores);
scores = [6];
print(scores[0]);
value: any = 1;
value = "two";
print(value);
value = true;
result = if (true) { n: int = 7; n } else { 0 };
item = { n: result };
item.n = 8;
let legacy = item.n;
var explicit = legacy;
explicit = explicit + 1;
set fixed = explicit;
const constant = fixed;
print(value, constant);
"#;
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("first-assignment.ky");
    fs::write(&file, source).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let native = Command::new(cli).arg(&file).output().unwrap();
    assert!(native.status.success(), "{native:?}");
    let expected = ["shadow", "3 2", "[5]", "6", "two", "true 9"];
    assert_eq!(
        String::from_utf8(native.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        expected
    );

    let mut repl = Command::new(cli)
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = repl.stdin.take().unwrap();
    write!(input, "{source}count = \"bad\"\nprint(count)\n:quit\n").unwrap();
    drop(input);
    let output = repl.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        stderr.lines().collect::<Vec<_>>(),
        [
            "1:1: cannot assign str to int",
            "  <repl history>:1:1: binding initialized here"
        ]
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, transcript) = stdout.split_once('\n').unwrap();
    let transcript = transcript.replace(">> ", "").replace(".. ", "");
    assert_eq!(
        transcript.lines().collect::<Vec<_>>(),
        expected.into_iter().chain(["4"]).collect::<Vec<_>>()
    );
}

#[test]
fn first_assignment_diagnostic_points_to_the_original_binding() {
    let source = "fn f(): void {\n    count = 1;\n    fn change(): void { count = \"two\"; }\n}\n";
    let output = check_stdin_json(source);
    assert_eq!(output.status.code(), Some(1));
    let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    let error = &payload["diagnostics"][0];
    assert_eq!(error["code"], "KSEM1505");
    assert_eq!(error["message"], "cannot assign str to int");
    assert_eq!(
        error["range"]["start"],
        serde_json::json!({"line": 3, "column": 25})
    );
    let start = source.find("count").unwrap();
    assert_eq!(
        error["labels"][0]["range"],
        serde_json::json!({
            "start": {"line": 2, "column": 5},
            "end": {"line": 2, "column": 10},
            "bytes": {"start": start, "end": start + 5}
        })
    );
}

#[test]
fn first_assignment_preserves_scope_and_existing_assignment_errors() {
    for (source, message) in [
        ("{ local = 1; } print(local);", "unknown binding 'local'"),
        ("name = name + 1;", "unknown binding 'name'"),
        (
            "const fixed = 1; { fixed = 2; }",
            "immutable binding 'fixed'",
        ),
        ("count = 1; count: int = 2;", "duplicate binding"),
        (
            "scores: array<int> = []; scores[0] = \"bad\";",
            "expected int",
        ),
        ("scores: array<int> = []; scores = [\"bad\"];", "scores[0]"),
        ("scores: array<int>;", "expected '='"),
        ("missing[0] = 1;", "unknown binding 'missing'"),
        ("missing.field = 1;", "unknown builtin namespace member"),
        ("loop (; false; missing = 1) {}", "unknown binding"),
        (
            "use std::io as files; files = 1;",
            "cannot assign to an imported binding",
        ),
    ] {
        let output = check_stdin(source, "text");
        assert_eq!(output.status.code(), Some(1), "{source}");
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains(message), "{source}: {error}");
    }
}

#[test]
fn inferred_class_fields_run_in_native_and_repl() {
    let source = r#"
intf Counted { count: int; }
class Base {
    public count = 1 + 1;
    public static total = 0;
    hidden = 3;
    public fn readHidden(): int { return self.hidden; }
}
class Counter extends Base implements Counted {
    public start: int;
    public pending: int;
    public label: str? = null;
    public value: any = 0;
    public init(start: int) { print(self.start); self.start = start; self.count = start + 1; }
}
counter = new Counter(4);
other = new Counter(9);
view: Counted = counter;
print(view.count, counter.start, counter.pending, counter.label, counter.readHidden());
counter.count = counter.count + 1;
counter.value = "ready";
counter.pending = 8;
Counter.total = counter.count;
print(counter.count, other.count, counter.value, counter.pending, Counter.total);
"#;
    let invalid = [
        ("counter.count = \"bad\";", "expected int, found str"),
        ("counter.start = \"bad\";", "expected int, found str"),
        ("Counter.total = \"bad\";", "expected int, found str"),
    ];
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("class-fields.ky");
    fs::write(&file, source).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let native = Command::new(cli).arg(&file).output().unwrap();
    assert!(native.status.success(), "{native:?}");
    let expected = ["null", "null", "5 4 null null 3", "6 10 ready 8 6"];
    assert_eq!(
        String::from_utf8(native.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        expected
    );
    for (write, message) in invalid {
        let output = check_stdin_json(&format!("{source}{write}"));
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let error = &payload["diagnostics"][0];
        assert_eq!(error["code"], "KSEM1505");
        assert_eq!(error["message"], message);
        let start = source.len() + write.find('"').unwrap();
        assert_eq!(
            error["range"]["bytes"],
            serde_json::json!({"start": start, "end": start + 5})
        );
    }

    let mut repl = Command::new(cli)
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = repl.stdin.take().unwrap();
    write!(input, "{source}").unwrap();
    for (write, _) in invalid {
        writeln!(input, "{write}").unwrap();
    }
    writeln!(
        input,
        "print(counter.count, counter.start, Counter.total)\n:quit"
    )
    .unwrap();
    drop(input);
    let output = repl.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr.lines().count(), invalid.len(), "{stderr}");
    assert_eq!(
        stderr.matches("expected int, found str").count(),
        invalid.len()
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, transcript) = stdout.split_once('\n').unwrap();
    let transcript = transcript.replace(">> ", "").replace(".. ", "");
    assert_eq!(
        transcript
            .lines()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>(),
        expected.into_iter().chain(["6 4 6"]).collect::<Vec<_>>()
    );
}

#[test]
fn inferred_class_fields_require_a_usable_type_and_keep_member_checks() {
    for (source, code, message) in [
        (
            "class C { value = null; }",
            "KSEM1508",
            "field initializer of type null requires a type annotation",
        ),
        (
            "fn dynamic(): any { return 0; } class C { value = dynamic(); }",
            "KSEM1508",
            "field initializer of type any requires a type annotation",
        ),
        (
            "fn noop(): void {} class C { value = noop(); }",
            "KSEM1508",
            "field initializer of type void requires a type annotation",
        ),
        ("class C { value; }", "K0000", "expected ':'"),
        (
            "intf Required { value: str; } class C implements Required { public value = 0; }",
            "KSEM1506",
            "class does not implement interface contract",
        ),
        (
            "class Base { value = 0; } class C extends Base { value = 1; }",
            "K0000",
            "duplicate class member",
        ),
        (
            "class C { value = 0; } c = new C(); print(c.value);",
            "K0000",
            "inaccessible field",
        ),
        (
            "class C { value: int; public init() { self.value = \"bad\"; } }",
            "KSEM1505",
            "expected int, found str",
        ),
        (
            "class C { public count = 0; public label = \"bad\"; } c = new C(); c.count = c.label;",
            "KSEM1505",
            "expected int, found str",
        ),
    ] {
        let output = check_stdin_json(source);
        assert_eq!(output.status.code(), Some(1), "{source}\n{output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let error = &payload["diagnostics"][0];
        assert_eq!(error["code"], code, "{source}");
        assert_eq!(error["message"], message, "{source}");
        if source.contains("= null") {
            let start = source.find("null").unwrap();
            assert_eq!(
                error["range"]["bytes"],
                serde_json::json!({"start": start, "end": start + 4})
            );
        }
    }
}

#[test]
fn void_arrow_captures_and_runs_after_its_parent_returns() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("callback.kyna");
    fs::write(
        &file,
        include_str!("../../../examples/language/void_arrow.kyna"),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "Shutting down..."
    );
}
