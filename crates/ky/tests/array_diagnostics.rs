use std::io::Write;
use std::process::{Command, Stdio};

fn invoke(args: &[&str], text: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn method_errors_use_real_tokens_even_at_eof() {
    let prefix = "const a:array<int> = [1]; ";
    for (call, span, message) in [
        ("a.push(\"x\");", "\"x\"", "expected int, found str"),
        ("a.setAt(0,\"雪\");", "\"雪\"", "expected int, found str"),
        ("a.push();", "push", "incorrect argument count for 'push'"),
        (
            "a.first(1);",
            "first",
            "incorrect argument count for 'first'",
        ),
        (
            "a.isEmpty(1);",
            "isEmpty",
            "incorrect argument count for 'isEmpty'",
        ),
        ("a.get(false);", "get", "expected int, found bool"),
    ] {
        let source = format!("{prefix}{call}");
        let output = invoke(&["check", "-", "--json"], &source);
        assert!(!output.status.success(), "{output:?}");
        let json: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let d = &json["diagnostics"][0];
        let start = source.find(span).unwrap();
        assert_eq!(d["range"]["bytes"]["start"], start, "{d}");
        assert_eq!(d["range"]["bytes"]["end"], start + span.len(), "{d}");
        assert!(d["message"].as_str().unwrap().contains(message), "{d}");
        let direct = kyna_sdk::check_detailed(&source).unwrap_err();
        assert_eq!((direct.start, direct.end), (start, start + span.len()));
    }
}

#[test]
fn repl_recovers_after_invalid_push() {
    let out = invoke(
        &["repl", "--no-interactive"],
        "const a:array<int> = [1];\na.push(\"x\");\nprint(\"sentinel\",a[0]);\n",
    );
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        log.contains("expected int, found str")
            && String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|l| l.ends_with("sentinel 1"))
            && !log.contains("panicked"),
        "{log}"
    );
}

#[test]
fn missing_member_in_an_array_points_at_the_incomplete_item() {
    let source = "intf Actor { x:int; y?:int; } const actors:array<Actor> = [{x:1},{z:2}];";
    let d = kyna_sdk::check_detailed(source).unwrap_err();
    assert!(
        d.message
            .contains("actors[1].x: missing required field of type int"),
        "{d}"
    );
    assert_eq!(&source[d.start..d.end], "{z:2}");
}
