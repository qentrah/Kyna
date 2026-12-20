use serde_json::Value;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn check(file: &str, input: Option<&str>) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
        .args(["check", file, "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(src) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(src.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    let report: Value = serde_json::from_slice(&out.stderr).unwrap();
    let d = &report["diagnostics"][0];
    assert_eq!(d["code"], "KSEM1507", "{report}");
    d.clone()
}

#[test]
fn wrong_return_highlights_the_value_in_file_and_stdin() {
    let src = "fn testError(): int { return false; }";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.ky");
    fs::write(&path, src).unwrap();
    for d in [check("-", Some(src)), check(path.to_str().unwrap(), None)] {
        assert_eq!(d["message"], "expected int, found bool");
        assert_eq!(
            d["range"],
            serde_json::json!({"bytes":{"start":29,"end":34},"start":{"line":1,"column":30},"end":{"line":1,"column":35}})
        );
    }
}

#[test]
fn retain_specific_element_and_expression_spans() {
    for (src, highlight) in [
        ("fn f(): array<int> {return [1, \"雪\"];}", "\"雪\""),
        ("fn f(): int {return (false);}", "false"),
        ("fn f(n:int): int {return n > 0;}", "n > 0"),
        ("fn f(): int {return;}", "return"),
    ] {
        let error = kyna_sdk::check_detailed(src).unwrap_err();
        assert_eq!(&src[error.start..error.end], highlight, "{error}");
    }
}

#[test]
fn linked_return_spans_remap_both_ends() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("main.ky");
    let source = "export fn bad(n:int):int {\n  return n >\n    0;\n}";
    fs::write(dir.path().join("actor.ky"), source).unwrap();
    fs::write(&path, "import {bad} from \"./actor.ky\"; print(bad(1));").unwrap();
    let d = check(path.to_str().unwrap(), None);
    assert!(d["file"].as_str().unwrap().ends_with("actor.ky"));
    assert_eq!(
        d["range"]["start"],
        serde_json::json!({"line":2,"column":10})
    );
    assert_eq!(d["range"]["end"], serde_json::json!({"line":3,"column":6}));
    let bytes = &d["range"]["bytes"];
    assert_eq!(
        &source[bytes["start"].as_u64().unwrap() as usize..bytes["end"].as_u64().unwrap() as usize],
        "n >\n    0"
    );
}
