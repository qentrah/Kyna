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

#[test]
fn typed_float_updates_preserve_shared_slots_and_report_bad_accesses() {
    let source = r#"fn update(a:array<float>,k:int):float {
    a[k]=a[k]*0.5+1.0;
    return a[k];
}
fn fill(a:array<float>,k:int,n:float):void {a[k]=n;}
const values:array<float>=[2.0,4.0];
const alias:array=values;
alias[0]="old";
fill(values,0,5.0);
print(update(values,0), update(values,1),alias[0]);
"#;
    for args in [["run", "-"], ["repl", "--no-interactive"]] {
        let out = invoke(&args, source);
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("3.5 3 3.5"),
            "{out:?}"
        );
    }
    for (suffix, code) in [
        ("fill(values,-1,0.0);", "KRT2104"),
        ("alias[1]=\"bad\"; update(values,1);", "KRT2200"),
        ("fill(values,2,0.0);", "KRT2104"),
    ] {
        let out = invoke(&["run", "-", "--json"], &format!("{source}{suffix}"));
        assert!(!out.status.success(), "{out:?}");
        let json: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
        assert_eq!(json["diagnostics"][0]["code"], code, "{json}");
        assert!(!json["diagnostics"][0]["callFrames"]
            .as_array()
            .unwrap()
            .is_empty());
    }
}

#[test]
fn corrected_repl_initializer_can_reuse_its_name() {
    let result = invoke(
        &["repl", "--no-interactive"],
        "const raw:any = \"oops\";\nconst v:int=raw;\nconst v:int=42;\nprint(v,raw);\n",
    );
    let errors = String::from_utf8_lossy(&result.stderr);
    assert!(errors.contains("KRT2200"), "{errors}");
    assert!(
        !errors.contains("duplicate binding") && !errors.contains("KRT1000"),
        "{errors}"
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("42 oops"));
}

#[test]
fn typed_collection_and_index_operations_agree_in_native_and_repl() {
    let source = r#"intf Counts { [key: str]: int; }
const counts: Counts = {ok: 1};
counts["ok"] = 5;
fn second(i:int, index:int):bool {return i == 2 && index == 1;}
const xs:array<int> = unique([1,1,2]);
const found:int? = find(xs,second);
print(counts["ok"],found,xs.some(second),xs.every(second),dequeue(xs),pop(xs),peekQueue(xs));
"#;
    for args in [["run", "-"], ["repl", "--no-interactive"]] {
        let output = invoke(&args, source);
        assert!(output.status.success(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("5 2 true false 1 2 null"),
            "{output:?}"
        );
    }
}
