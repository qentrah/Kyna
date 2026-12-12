//! End-to-end checks for optimized standalone builds.
use std::{env, fs, process::Command};

#[test]
fn traced_integer_failures_keep_the_operator_and_caller_after_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("operators.ky");
    let exe = dir.path().join(format!("app{}", env::consts::EXE_SUFFIX));
    let program = r#"fn compute(x: int, y: int): bool {
    return (x - y) * (x + y) % y == 1;
}
try { compute(3, 0); } catch (failure) { print(failure.code); }
print(compute(argInt(0), argInt(1)));
"#;
    fs::write(&source, program).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("build")
        .arg(source)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    for (x, y, operator) in [
        (i64::MIN, 1, "-"),
        (i64::MAX, 1, "+"),
        (4_000_000_000, 1, "*"),
        (5, 0, "%"),
    ] {
        let output = Command::new(&exe)
            .args([x.to_string(), y.to_string()])
            .env("KYNA_DIAGNOSTIC_FORMAT", "json")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "KRT2201");
        let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let diagnostic = &report["diagnostics"][0];
        let offset = program.find(operator).unwrap();
        assert_eq!(diagnostic["range"]["bytes"]["start"], offset);
        assert_eq!(diagnostic["range"]["bytes"]["end"], offset + 1);
        assert_eq!(diagnostic["callFrames"][0]["function"], "compute");
        assert_eq!(diagnostic["callFrames"][1]["line"], 5);
    }
}

#[cfg(unix)]
#[test]
fn custom_rustc_is_used_for_version_runtime_and_application() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let wrapper = dir.path().join("compiler proxy");
    fs::write(
        &wrapper,
        r#"#!/bin/sh
echo "$@" >> "$KY_TEST_LOG"
exec "$KY_TEST_COMPILER" "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let log = dir.path().join("calls");
    let src = dir.path().join("source.ky");
    fs::write(&src, "print(42);").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ky"));
    command
        .env("RUSTC", wrapper)
        .env(
            "KY_TEST_COMPILER",
            env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()),
        )
        .env("KY_TEST_LOG", &log)
        .env("KYNA_PRECOMPILE_RUNTIME", "1")
        .env("CARGO_TARGET_DIR", dir.path().join("cache"))
        .arg("build")
        .arg(src)
        .arg("-o")
        .arg(dir.path().join("app"));
    for _ in 0..2 {
        let result = command.output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let calls = fs::read_to_string(log).unwrap();
    assert_eq!(calls.lines().filter(|line| *line == "-vV").count(), 2);
    assert_eq!(calls.matches("--crate-type=rlib").count(), 1);
    assert_eq!(calls.matches("--crate-name kyna_app").count(), 2);
}

#[test]
fn conditional_integer_writes_keep_short_circuiting_and_failure_order() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("branch.ky");
    let exe = dir.path().join(format!("app{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"
        var checks = 0;
        fn choose(active: bool): bool { checks = checks + 1; return active; }
        fn update(active: bool, key: int, x: int): void {
            var data: array<int> = [17];
            try {
                if (choose(active)) { data[key] = x + 1; }
                if (active) { data[0] = x * 2; }
                if (active) { data[0] = 4 - x; }
            } catch (failure) { print(failure.code); }
            print(data[0], checks);
        }
        update(false, -1, 9223372036854775807);
        update(true, 0, 1);
        update(true, -1, 9223372036854775807);
        update(true, 1, 0);
        update(true, 0, 5000000000000000000);
    "#,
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
    for format in ["text", "json"] {
        let result = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", format)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&result.stdout)
                .lines()
                .collect::<Vec<_>>(),
            [
                "17 1",
                "3 2",
                "KRT2204",
                "17 3",
                "KRT2104",
                "17 4",
                "KRT2204",
                "5000000000000000001 5"
            ]
        );
    }
}

#[test]
fn automatic_cache_falls_back_when_unavailable_but_strict_mode_reports_failure() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("main.ky");
    let exe = dir
        .path()
        .join(format!("program{}", env::consts::EXE_SUFFIX));
    fs::write(&source, "print(intDiv(-17, 3));").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ky"));
    command
        .env_remove("KYNA_PRECOMPILE_RUNTIME")
        // A file in place of a directory fails even under a privileged account.
        .env("CARGO_TARGET_DIR", &source)
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&exe);
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = Command::new(&exe).output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "-5");
    let strict = command
        .env("KYNA_PRECOMPILE_RUNTIME", "1")
        .output()
        .unwrap();
    assert!(!strict.status.success());
    assert!(!strict.stderr.is_empty());
}
