use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn integer_division_keeps_precision_and_traps_invalid_operands() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("math.ky");
    let cases = r#"print(intDiv(9007199254740995, 2), intDiv(-7, 2), intDiv(7, -2), intDiv(-7, -2));
try { print(intDiv(0, 0)); } catch (err) { print(err.code); }
try { print(intDiv(-9223372036854775807 - 1, -1)); } catch (err) { print(err.code); }
print(7 / 2);"#;
    fs::write(&src, cases).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&src)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected = "4503599627370497 -3 -3 3\nKRT2201\nKRT2204\n3.5";
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .replace("\r\n", "\n")
            .trim(),
        expected
    );

    let mut proc = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(dir.path())
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(proc.stdin.take().unwrap(), "{cases}\n:quit").unwrap();
    let result = proc.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    for line in expected.lines() {
        assert!(stdout.contains(line), "{result:?}");
    }
    for invalid in ["intDiv(1.5, 2);", "intDiv(1, false);", "intDiv(2);"] {
        fs::write(&src, invalid).unwrap();
        let check = Command::new(env!("CARGO_BIN_EXE_ky"))
            .arg("check")
            .arg(&src)
            .output()
            .unwrap();
        assert!(!check.status.success(), "{invalid}");
    }
}

#[test]
fn native_integer_collections_keep_input_order_and_mixed_numeric_equality() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("arrays.ky");
    fs::write(
        &src,
        r#"var values: array<int> = [];
for (var i = 0; i < 100; i = i + 1) { push(values, 4 - i % 9); }
var ordered = sort(values);
var distinct = unique(values);
print(len(values), values[0], ordered[0], ordered[99], len(distinct), distinct[0], distinct[8]);
print(len(unique([2, 2.0, 1, 1.0, 3])));
try { var bad = sort([true]); } catch (err) { print(err.code); }"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&src)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .replace("\r\n", "\n")
            .trim(),
        "100 4 -4 4 9 4 -4\n3\nKCOL1007"
    );
}

#[test]
fn branch_selection_checks_only_the_chosen_arithmetic_and_evaluates_the_condition_once() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("select.ky");
    fs::write(
        &src,
        r#"fn exercise(x: int, enabled: bool): void {
    var calls = 0;
    fn choose(): bool { calls = calls + 1; return enabled; }
    var result = 9;
    try {
        if (choose()) { result = result + x * 3; }
        else { result = result - 1; }
    } finally { print(calls, result); }
}
exercise(9223372036854775807, false);
exercise(3, true);
exercise(9223372036854775807, true);"#,
    )
    .unwrap();
    let exe = dir
        .path()
        .join(format!("branch{}", std::env::consts::EXE_SUFFIX));
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for mode in ["text", "json"] {
        let result = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", mode)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(
            String::from_utf8_lossy(&result.stdout)
                .replace("\r\n", "\n")
                .trim(),
            "1 8\n1 18\n1 9"
        );
        if mode == "json" {
            let report: serde_json::Value = serde_json::from_slice(&result.stderr).unwrap();
            let diagnostic = &report["diagnostics"][0];
            assert_eq!(diagnostic["code"], "KRT2204");
            assert_eq!(diagnostic["range"]["start"]["line"], 6);
            assert!(diagnostic["message"].as_str().unwrap().contains("multiply"));
        }
    }
}
