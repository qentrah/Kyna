use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

const KY: &str = env!("CARGO_BIN_EXE_ky");

#[test]
fn native_and_repl_preserve_numeric_types_and_aliases() {
    let dir = tempfile::tempdir().unwrap();
    let program = r#"use std::math as m;
const large: int = m.clamp(9007199254740993, 1, 9007199254740994);
const middle: float = mathClamp(0.25, 0.0, 1.0);
print(large, middle, m.sin(0.0), mathCos(0.0), math.sin(-1.5707963267948966), m.cos(3.141592653589793));
print(m.clamp(-3,0,9),m.clamp(10,0,9),m.clamp(1.0,1.0,1.0));"#;
    fs::write(dir.path().join("main.ky"), program).unwrap();
    let native = Command::new(KY)
        .current_dir(dir.path())
        .args(["run", "main.ky"])
        .output()
        .unwrap();
    let mut session = Command::new(KY)
        .current_dir(dir.path())
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(session.stdin.take().unwrap(), "{program}\n:quit").unwrap();
    for out in [native, session.wait_with_output().unwrap()] {
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains("9007199254740993 0.25 0 1 -1 -1"), "{text}");
        assert!(text.contains("0 9 1"), "{text}");
    }
}

#[test]
fn math_errors_select_the_argument_or_member() {
    let dir = tempfile::tempdir().unwrap();
    for (source, token, code) in [
        ("math.sin(false);", "false", "KSEM1205"),
        ("math.cos(42);", "42", "KSEM1205"),
        ("math.clamp(0.5, 2, 1.0);", "2", "KSEM1205"),
        ("math.clamp(4, 0, 9.0);", "9.0", "KSEM1205"),
        ("math.clamp(1, 2);", "clamp", "KSEM1204"),
        ("use std::math as m; m.cos();", "cos", "KSEM1204"),
    ] {
        fs::write(dir.path().join("bad.ky"), source).unwrap();
        let out = Command::new(KY)
            .current_dir(dir.path())
            .args(["check", "bad.ky", "--json"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let json: serde_json::Value = serde_json::from_slice(&out.stderr).unwrap();
        let d = &json["diagnostics"][0];
        assert_eq!(d["code"], code, "{d}");
        let bytes = &d["range"]["bytes"];
        let start = bytes["start"].as_u64().unwrap() as usize;
        let end = bytes["end"].as_u64().unwrap() as usize;
        assert_eq!(&source[start..end], token, "{d}");
        assert_eq!(start, source.rfind(token).unwrap(), "{d}");
    }
}
