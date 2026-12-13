use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

const PROGRAM: &str = r#"
fn for(x: int): int { return x * 2; }
class Counter {
    public fn for(n: int): int {
        var sum = 0;
        outer: for (var i = 0; i < n; i = i + 1) {
            loop { if (i == 2) { continue outer; } break; }
            sum = sum + i;
        }
        return sum;
    }
}
var counter = new Counter();
for(1);
print(counter.for(5), for(5));
var sum = 0;
for (;;) { sum = sum + 1; if (sum == 2) { break; } }
loop (var k = 0; k < 2; k = k + 1) { sum = sum + 1; }
while (sum < 5) { sum = sum + 1; }
print(sum);
"#;

#[test]
fn contextual_for_preserves_calls_methods_labels_and_other_loops() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("main.ky");
    fs::write(&src, PROGRAM).unwrap();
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
        "8 10\n5"
    );
}

#[test]
fn for_initializer_can_shadow_a_named_import() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("lib.ky"),
        "export const i = 3; export fn for(x: int): int { return x; }",
    )
    .unwrap();
    let src = dir.path().join("main.ky");
    fs::write(
        &src,
        r#"import {i, for} from "./lib.ky";
var sum = 0;
i: for (var i = i; i < 6; i = i + 1) {
    if (i == 4) { continue i; }
    sum = sum + for(i);
}
print(sum, i);"#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(src)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "8 3");
}

#[test]
fn interactive_for_recovers_after_malformed_or_non_boolean_conditions() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(dir.path())
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"var total = 0;
for (var i = 0; i < 5; i = i + 1) { if (i == 2) { continue; } total = total + i; }
print("before", total);
for (var i = 0; 1; i = i + 1) { break; }
for (var i = 0; i < 2) { break; }
for (var i = 0) { break; }
print(i);
print("after", total + 1);
:quit
"#,
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{err}");
    assert!(
        stdout.contains("before 8") && stdout.contains("after 9"),
        "{stdout} {err}"
    );
    assert!(err.contains("unknown binding 'i'"), "{err}");
    assert!(err.contains("expected bool, found int"), "{err}");
    assert_eq!(err.matches("expected ';'").count(), 2, "{err}");
    assert_eq!(err.lines().count(), 4, "{err}");
}

#[test]
fn condition_type_error_uses_the_original_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("bad.ky");
    let text = "for (var i = 0; 123; i = i + 1) { break; }";
    fs::write(&src, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("check")
        .arg(src)
        .arg("--json")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    let d = &report["diagnostics"][0];
    assert_eq!(d["code"], "KSEM1304");
    assert_eq!(d["range"]["bytes"]["start"], text.find("123").unwrap());
}
