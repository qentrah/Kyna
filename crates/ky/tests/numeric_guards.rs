use std::{env, fs, process::Command};

#[test]
fn paired_updates_preserve_partial_results_and_the_original_trace() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("pairs.ky");
    let exe = dir.path().join(format!("pairs{}", env::consts::EXE_SUFFIX));
    fs::write(
        &src,
        r#"fn update(n: int): void {
    var input: array<float> = [1.0, 2.0, 3.0, 4.0];
    var a: array<float> = [0.0, 0.0, 0.0, 0.0];
    var b: array<float> = [1.0, 2.0];
    try {
        loop (var i = 0; i < n; i = i + 1) {
            a[i] = a[i] + 2.0 * input[i];
            b[i] = b[i] + 3.0 * input[i];
        }
    } finally { print(a[0], a[1], a[2], a[3], b[0], b[1]); }
}
fn outer(n: int): void {
    try { update(n); } finally {
        try { throw "handled"; } catch (failure) { print("cleanup"); }
        if (n == 5) { throw "replacement"; }
    }
}
outer(argInt(0));"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&src)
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
        for (n, prefix) in [
            ("2", "2 4 0 0 4 8"),
            ("4", "2 4 6 0 4 8"),
            ("5", "2 4 6 0 4 8"),
        ] {
            let run = Command::new(&exe)
                .env("KYNA_DIAGNOSTIC_FORMAT", mode)
                .arg(n)
                .output()
                .unwrap();
            assert_eq!(run.status.success(), n == "2");
            assert_eq!(
                String::from_utf8_lossy(&run.stdout)
                    .replace("\r\n", "\n")
                    .trim(),
                format!("{prefix}\ncleanup")
            );
            if mode == "json" && n != "2" {
                let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
                let d = &report["diagnostics"][0];
                if n == "4" {
                    assert_eq!(d["code"], "KRT2104");
                    assert_eq!(d["range"]["start"]["line"], 8);
                    assert_eq!(d["callFrames"][0]["function"], "update");
                    assert_eq!(d["callFrames"][1]["function"], "outer");
                } else {
                    assert_eq!(d["code"], "KVM2301");
                    assert_eq!(d["range"]["start"]["line"], 15);
                    assert_eq!(d["callFrames"][0]["function"], "outer");
                }
            }
        }
    }
}

#[test]
fn scaled_subtraction_clears_only_consumed_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("clear.ky");
    let exe = dir.path().join(format!("clear{}", env::consts::EXE_SUFFIX));
    fs::write(
        &src,
        r#"fn consume(n: int): void {
        var a: array<float> = [10.0, 20.0];
        var b: array<float> = [1.0, 2.0, 3.0];
        try {
            loop (var i = 0; i < n; i = i + 1) {
                a[i] = a[i] - 1.5 * b[i];
                b[i] = 0.0;
            }
        } catch (failure) { print(failure.code); }
        print(a[0], a[1], b[0], b[1], b[2]);
    }
    consume(1); consume(2); consume(3);"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(&src)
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
        let run = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", mode)
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(
            String::from_utf8_lossy(&run.stdout)
                .replace("\r\n", "\n")
                .trim(),
            "8.5 20 0 2 3\n8.5 17 0 0 3\nKRT2104\n8.5 17 0 0 3"
        );
    }
}
