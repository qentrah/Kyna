use std::{env, fs, process::Command};

#[test]
fn scaled_add_preserves_checked_offsets_partial_writes_and_error_locations() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("scaled-add.ky");
    let exe = dir
        .path()
        .join(format!("scaled-add{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"fn apply(row: int, start: int, count: int): void {
    var input: array<float> = [1.0, 3.0, 5.0];
    var output: array<float> = [10.0, 20.0, 30.0, 40.0];
    const scale = 1.5;
    try {
        loop (var i = 0; i < count; i = i + 1) {
            const q = row * 2 + i;
            output[q] = output[q] + scale * input[start + i];
        }
    } finally {
        print(output[0], output[1], output[2], output[3]);
    }
}
if (argInt(3) == 1) {
    try { apply(argInt(0), argInt(1), argInt(2)); }
    catch (failure) { print(failure.code); }
} else {
    apply(argInt(0), argInt(1), argInt(2));
}"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = |mode: &str, args: [i64; 4]| {
        Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", mode)
            .args(args.map(|x| x.to_string()))
            .output()
            .unwrap()
    };
    for mode in ["text", "json"] {
        for (args, expected) in [
            ([1, 1, 2, 1], "10 20 34.5 47.5"),
            ([i64::MAX, -1, 0, 1], "10 20 30 40"),
            ([i64::MAX, -1, -1, 1], "10 20 30 40"),
            ([0, 1, 3, 1], "14.5 27.5 30 40\nKRT2104"),
            ([1, 0, 3, 1], "10 20 31.5 44.5\nKRT2104"),
            ([0, -1, 1, 1], "10 20 30 40\nKRT2104"),
            ([i64::MAX, -1, 1, 1], "10 20 30 40\nKRT2204"),
        ] {
            let output = run(mode, args);
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&output.stdout)
                    .replace("\r\n", "\n")
                    .trim_end(),
                expected
            );
        }
    }
    for (args, code, line) in [
        ([0, 1, 3, 0], "KRT2104", 8),
        ([i64::MAX, 0, 1, 0], "KRT2204", 7),
    ] {
        let output = run("json", args);
        assert_eq!(output.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let error = &report["diagnostics"][0];
        assert_eq!(error["code"], code);
        assert_eq!(error["callFrames"][0]["function"], "apply");
        assert_eq!(error["range"]["start"]["line"], line);
    }
}
