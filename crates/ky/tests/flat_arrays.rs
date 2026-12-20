use std::{
    io::Write,
    process::{Command, Stdio},
};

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
fn array_items_have_independent_budgets() {
    let items = (0..1024)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let code = format!("const ids: array<int> = [{items}];\nprint(len(ids), ids[0], ids[1023]);\n");
    for args in [["run", "-"], ["repl", "--no-interactive"]] {
        let out = invoke(&args, &code);
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1024 0 1023"),
            "{out:?}"
        );
    }
    let invalid = format!("const ids: array<int> = [{items},\"bad\"];");
    let out = invoke(&["check", "-", "--json"], &invalid);
    assert!(!out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(
        report["diagnostics"][0]["range"]["bytes"]["start"],
        invalid.find("\"bad\"").unwrap(),
        "{report}"
    );
}

#[test]
fn arrays_do_not_reset_expression_or_recursion_limits() {
    for (source, needle) in [
        (
            format!("print({}0{});", "[".repeat(40), "]".repeat(40)),
            "nesting",
        ),
        (format!("print([0,{}1]);", "1+".repeat(140)), "256-token"),
        (format!("print({}1);", "[1][0]+".repeat(140)), "256-token"),
    ] {
        let out = invoke(&["check", "-"], &source);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(needle),
            "{out:?}"
        );
    }
}
