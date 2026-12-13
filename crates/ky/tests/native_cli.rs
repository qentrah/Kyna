use std::env;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn build_runs_and_failed_rebuild_preserves_output() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = env::temp_dir().join(format!("ky cli {} {nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("double.ky");
    let exe = dir
        .join("application")
        .with_extension(env::consts::EXE_EXTENSION);
    let cli = env!("CARGO_BIN_EXE_ky");
    let program =
        "fn double(x: int): int { return x * 2; } var n: int = argInt(0); print(double(n));";
    fs::write(&source, program).unwrap();

    let check = Command::new(cli)
        .arg("check")
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let build = || {
        Command::new(cli)
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap()
    };
    let first = build();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let original = fs::read(&exe).unwrap();
    let same = Command::new(cli)
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&source)
        .output()
        .unwrap();
    assert!(!same.status.success());
    assert_eq!(fs::read_to_string(&source).unwrap(), program);

    fs::write(&source, "var = ;").unwrap();
    assert!(!build().status.success());
    assert_eq!(original, fs::read(&exe).unwrap());
    fs::remove_file(source).unwrap();
    for (argument, expected) in [("21", "42"), ("-3", "-6")] {
        let run = Command::new(&exe).arg(argument).output().unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(String::from_utf8(run.stdout).unwrap().trim_end(), expected);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn optimized_scalar_code_preserves_shared_writes_and_square_overflow() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("bounds.ky");
    let exe = dir
        .path()
        .join(format!("bounds{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        "var shared = 0;
fn store(x: int): int { shared = x; return x * x; }
var value = argInt(0);
fn identity(x: int): int { return x; }
var callback = identity;
if (value != 0) { callback = store; }
var fixed = identity;
print(fixed(callback(value)), shared);",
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
    for x in [3_037_000_499_i64, -3_037_000_499, 0] {
        let run = Command::new(&exe).arg(x.to_string()).output().unwrap();
        assert!(run.status.success());
        assert_eq!(
            String::from_utf8(run.stdout).unwrap().trim_end(),
            format!("{} {x}", x * x)
        );
    }
    for x in [3_037_000_500_i64, -3_037_000_500, i64::MIN, i64::MAX] {
        for mode in ["text", "json"] {
            let run = Command::new(&exe)
                .env("KYNA_DIAGNOSTIC_FORMAT", mode)
                .arg(x.to_string())
                .output()
                .unwrap();
            assert_eq!(run.status.code(), Some(1));
            if mode == "json" {
                let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
                let error = &report["diagnostics"][0];
                assert_eq!(error["code"], "KRT2204");
                assert_eq!(error["callFrames"][0]["function"], "store");
                assert_eq!(error["range"]["start"]["line"], 2);
            } else {
                assert_eq!(
                    String::from_utf8(run.stderr).unwrap().trim_end(),
                    "KRT2204: integer overflow while evaluating 'multiply'"
                );
            }
        }
    }
}

#[test]
fn typed_array_indexing_preserves_aliases_and_runtime_errors() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("arrays.ky");
    let exe = dir
        .path()
        .join(format!("arrays{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"fn main(): void {
    var numbers: array<int> = [1, 2];
    var alias = numbers;
    numbers[0] = 40 + 2;
    print(alias[0]);
    var index = argInt(0);
    if (index == 2) {
        var dynamic: array = numbers;
        push(dynamic, "string");
    }
    print(numbers[index]);
}
main();"#,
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
    let valid = Command::new(&exe).arg("0").output().unwrap();
    assert!(valid.status.success());
    assert_eq!(
        String::from_utf8_lossy(&valid.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["42", "42"]
    );
    for (argument, code) in [("-1", "KRT2104"), ("2", "KRT2200")] {
        let run = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", "json")
            .arg(argument)
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
        assert_eq!(report["diagnostics"][0]["code"], code);
        assert_eq!(report["diagnostics"][0]["range"]["start"]["line"], 11);
    }
}

#[test]
fn concurrent_builds_share_a_precompiled_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("arithmetic.ky");
    let cache = dir.path().join("cache");
    fs::write(&source, "print(argInt(0) * 2);").unwrap();

    let start = |name: &str| {
        let exe = dir
            .path()
            .join(format!("{name}{}", env::consts::EXE_SUFFIX));
        let child = Command::new(env!("CARGO_BIN_EXE_ky"))
            .env("CARGO_TARGET_DIR", &cache)
            .env_remove("KYNA_PRECOMPILE_RUNTIME")
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(&exe)
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        (exe, child)
    };
    let builds = [start("first"), start("second")];
    for (exe, child) in builds {
        let build = child.wait_with_output().unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(exe).arg("21").output().unwrap();
        assert!(run.status.success());
        assert_eq!(String::from_utf8_lossy(&run.stdout).trim_end(), "42");
    }

    let keys: Vec<_> = fs::read_dir(cache.join("kyna-standalone-runtime"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(keys.len(), 1);
    let archive = keys[0].join("libkyna_precompiled_runtime.rlib");
    assert!(archive.is_file());
    fs::write(&archive, b"!<arch>\ntruncated").unwrap();
    for (exe, child) in [start("repair-first"), start("repair-second")] {
        let build = child.wait_with_output().unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(exe).arg("21").output().unwrap();
        assert!(run.status.success());
        assert_eq!(String::from_utf8_lossy(&run.stdout).trim_end(), "42");
    }
    assert!(fs::read(archive).unwrap().starts_with(b"!<arch>\n"));

    fs::write(
        &source,
        r#"try { print(10 / argInt(0)); } catch (failure) { print("caught"); }"#,
    )
    .unwrap();
    let (exe, child) = start("with-handler");
    let build = child.wait_with_output().unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(exe).arg("0").output().unwrap();
    assert!(run.status.success());
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim_end(), "caught");
    assert_eq!(
        fs::read_dir(cache.join("kyna-standalone-runtime"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn local_numeric_array_queries_preserve_boxing_and_empty_results() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("queries.ky");
    let exe = dir
        .path()
        .join("queries")
        .with_extension(env::consts::EXE_EXTENSION);
    fs::write(
        &source,
        r#"fn exercise(): void {
            var fixed: array<int> = [2, 7];
            print(len(fixed));
            print(fixed.last());
            print(fixed.get(0));
            print(fixed.get(-1));
            print(fixed.get(9223372036854775807));
            var shrinking: array<float> = [3.5];
            print(shrinking.get(0));
            print(shrinking.pop());
            print(shrinking.length());
            print(shrinking.get(0));
            print(shrinking.pop());
            print(shrinking.last());
            var shared: array<int> = [9];
            var alias = shared;
            print(alias.pop());
            print(len(shared));
        }
        exercise();"#,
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
    let run = Command::new(exe).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&run.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["2", "7", "2", "null", "null", "3.5", "3.5", "0", "null", "null", "null", "9", "0"]
    );
}

#[test]
fn local_int_arrays_keep_write_order_and_bounds_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("local-arrays.ky");
    let exe = dir
        .path()
        .join(format!("local-arrays{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"fn show(value: int): int { print(value); return value; }
fn exercise(index: int): int {
    var values: array<int> = [];
    push(values, 7);
    values[show(index)] = show(23);
    return values[index];
}
print(exercise(argInt(0)));"#,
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
    let success = Command::new(&exe).arg("0").output().unwrap();
    assert!(success.status.success());
    assert_eq!(
        String::from_utf8_lossy(&success.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["0", "23", "23"]
    );

    let failure = Command::new(&exe)
        .env("KYNA_DIAGNOSTIC_FORMAT", "json")
        .arg("-1")
        .output()
        .unwrap();
    assert_eq!(failure.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&failure.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["-1", "23"]
    );
    let report: serde_json::Value = serde_json::from_slice(&failure.stderr).unwrap();
    assert_eq!(report["diagnostics"][0]["code"], "KRT2104");
    assert_eq!(report["diagnostics"][0]["range"]["start"]["line"], 5);
}

#[test]
fn consecutive_integer_product_keeps_both_overflow_sites() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("consecutive.ky");
    let exe = dir
        .path()
        .join(format!("consecutive{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        "fn product(x: int): int { return x * (x + 1); }\nprint(product(argInt(0)));\n",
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
    for x in [-3_037_000_500_i64, -1, 0, 3_037_000_499] {
        let run = Command::new(&exe).arg(x.to_string()).output().unwrap();
        assert!(run.status.success());
        assert_eq!(
            String::from_utf8_lossy(&run.stdout).trim_end(),
            (x * (x + 1)).to_string()
        );
    }
    for (x, operator) in [
        (i64::MAX, "+"),
        (i64::MIN, "*"),
        (3_037_000_500, "*"),
        (-3_037_000_501, "*"),
    ] {
        let run = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", "json")
            .arg(x.to_string())
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(1));
        let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
        let error = &report["diagnostics"][0];
        assert_eq!(error["code"], "KRT2204");
        assert_eq!(
            error["range"]["start"]["column"],
            if operator == "+" { 41 } else { 36 }
        );
    }
}

#[test]
fn native_runtime_keeps_handlers_in_nested_callbacks() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("handlers.ky");
    let exe = dir
        .path()
        .join(format!("handlers{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"fn failAt(index: int): int { return 20 % index; }
fn run(): void {
    fn recover(): void {
        try {
            print(failAt(argInt(0)));
        } catch (failure) {
            print(failure.code);
        } finally {
            print("finished");
        }
    }
    recover();
}
run();"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .env("KYNA_PRECOMPILE_RUNTIME", "0")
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
    let run = Command::new(&exe).arg("0").output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&run.stdout)
            .lines()
            .collect::<Vec<_>>(),
        ["KRT2201", "finished"]
    );
    assert!(run.stderr.is_empty());
}

#[test]
fn bulk_fill_preserves_partial_writes_and_traced_bounds_errors() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("bulk-fill.ky");
    let exe = dir
        .path()
        .join(format!("bulk-fill{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"fn exercise(limit: int, recover: int): void {
    var values: array<int> = [];
    push(values, 1);
    push(values, 2);
    try {
        loop (var i = 0; i < limit; i = i + 1) { values[i] = 42; }
    } catch (failure) {
        if (recover == 0) { throw failure; }
        print(failure.code);
    }
    print(values[0], values[1]);
}
exercise(argInt(0), argInt(1));"#,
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
    for mode in ["text", "json"] {
        for (limit, expected) in [
            ("-1", "1 2"),
            ("0", "1 2"),
            ("1", "42 2"),
            ("2", "42 42"),
            ("3", "KRT2104\n42 42"),
        ] {
            let run = Command::new(&exe)
                .env("KYNA_DIAGNOSTIC_FORMAT", mode)
                .args([limit, "1"])
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&run.stdout)
                    .replace("\r\n", "\n")
                    .trim_end(),
                expected
            );
        }
    }
    let run = Command::new(&exe)
        .env("KYNA_DIAGNOSTIC_FORMAT", "json")
        .args(["3", "0"])
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&run.stderr).unwrap();
    assert_eq!(report["diagnostics"][0]["code"], "KRT2104");
    assert_eq!(
        report["diagnostics"][0]["message"],
        "array index 2 is out of bounds for length 2"
    );
}

#[test]
fn bulk_array_loops_preserve_float_limits_and_existing_elements() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("mixed-bound.ky");
    let exe = dir
        .path()
        .join(format!("mixed-bound{}", env::consts::EXE_SUFFIX));
    fs::write(
        &source,
        r#"fn exercise(limit: float): void {
    var values: array<int> = [];
    push(values, 0);
    push(values, 0);
    loop (var i = 0; i < limit; i = i + 1) { values[i] = 7; }
    print(values[0], values[1]);
}
fn append(count: int): void {
    var values: array<int> = [];
    push(values, 23);
    loop (var i = 0; i < count; i = i + 1) { push(values, 17); }
    print(values[0], values[count]);
}
exercise(1.5);
exercise(1.0);
exercise(-0.5);
append(0);
append(2);"#,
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
    for mode in ["text", "json"] {
        let run = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", mode)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&run.stdout)
                .lines()
                .collect::<Vec<_>>(),
            ["7 7", "7 0", "0 0", "23 23", "23 17"]
        );
    }
}

#[test]
fn numeric_and_nullable_types_check_dynamic_values_and_calls() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("nullable.ky");
    let exe = dir
        .path()
        .join("nullable")
        .with_extension(env::consts::EXE_EXTENSION);
    fs::write(
        &source,
        r#"
        fn echo(value: int?): int? { return value; }
        fn numeric(value: num): num { return value; }
        var target: any = echo;
        var numericTarget: any = numeric;
        var dynamic: any = "wrong";
        if (argInt(0) == 1) {
            var checked: int? = dynamic;
        } else if (argInt(0) == 2) {
            target(dynamic);
        } else if (argInt(0) == 3) {
            var checked: num = dynamic;
        } else if (argInt(0) == 4) {
            numericTarget(dynamic);
        } else if (argInt(0) == 5) {
            var numbers: array<num> = [];
            var unchecked: array = numbers;
            push(unchecked, dynamic);
            print(numbers[0]);
        } else {
            var n: num? = 3.5;
            print(n, target(7), target(null), numericTarget(1), numericTarget(2.5));
        }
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
    let success = Command::new(&exe).arg("0").output().unwrap();
    assert!(success.status.success());
    assert_eq!(
        String::from_utf8_lossy(&success.stdout).trim(),
        "3.5 7 null 1 2.5"
    );
    for (mode, expected) in [
        ("1", "int?"),
        ("2", "int?"),
        ("3", "num"),
        ("4", "num"),
        ("5", "num"),
    ] {
        let failure = Command::new(&exe).arg(mode).output().unwrap();
        assert!(!failure.status.success());
        assert!(String::from_utf8_lossy(&failure.stderr)
            .contains(&format!("KRT2200: expected '{expected}', got 'str'")));
    }
}

#[test]
fn literal_folding_preserves_checked_errors_and_short_circuiting() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("literal-arithmetic.ky");
    let exe = dir
        .path()
        .join("literal-arithmetic")
        .with_extension(env::consts::EXE_EXTENSION);
    fs::write(
        &source,
        r#"
        fn dividend(): int { print("dividend"); return 8; }
        fn check(): bool { print("condition"); return true; }
        print((3 * 5 + 2) % 7, (-9223372036854775807 - 1) % (-1), dividend() % 1);
        try { print((2 + 3) % 0); } catch (failure) { print(failure.code); }
        try { print(9223372036854775807 + 1); } catch (failure) { print(failure.code); }
        print((1 < 2) && !(3 >= 4), false && check(), false || check());
        try { print((1 % 0) < 3); } catch (failure) { print(failure.code); }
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
    let run = Command::new(exe).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&run.stdout)
            .lines()
            .collect::<Vec<_>>(),
        [
            "dividend",
            "3 0 0",
            "KRT2201",
            "KRT2204",
            "condition",
            "true false true",
            "KRT2201"
        ]
    );
}

#[test]
fn bulk_local_copy_and_shift_preserve_partial_writes() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("copy.ky");
    let exe = dir
        .path()
        .join("copy")
        .with_extension(env::consts::EXE_EXTENSION);
    fs::write(
        &source,
        r#"fn copy(): void {
        var source: array<int> = [7, 8];
        var destination: array<int> = [0, 0, 0];
        var count = argInt(0);
        try {
            loop (var i = 0; i < count; i = i + 1) { destination[i] = source[i]; }
        } catch (failure) { print(failure.code); }
        print(destination[0], destination[1], destination[2]);
    }
    fn shift(): void {
        var values: array<int> = [1, 2, 3];
        var count = argInt(0);
        try {
            loop (var i = 0; i < count; i = i + 1) { values[i] = values[i + 1]; }
        } catch (failure) { print(failure.code); }
        print(values[0], values[1], values[2]);
    }
    fn copyWhole(): void {
        var source: array<int> = [4, 5, 6];
        var destination: array<int> = [0, 0];
        try {
            loop (var i = 0; i < len(source); i = i + 1) { destination[i] = source[i]; }
        } catch (failure) { print(failure.code); }
        print(destination[0], destination[1]);
    }
    copy();
    shift();
    copyWhole();"#,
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
    for diagnostics in ["text", "json"] {
        for (count, output) in [
            ("-1", "0 0 0\n1 2 3\nKRT2104\n4 5"),
            ("2", "7 8 0\n2 3 3\nKRT2104\n4 5"),
            ("3", "KRT2104\n7 8 0\nKRT2104\n2 3 3\nKRT2104\n4 5"),
        ] {
            let run = Command::new(&exe)
                .env("KYNA_DIAGNOSTIC_FORMAT", diagnostics)
                .arg(count)
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), output);
        }
    }
}

#[test]
fn range_append_preserves_prefix_and_traced_execution_without_a_cache() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("range.ky");
    let exe = dir
        .path()
        .join("range")
        .with_extension(env::consts::EXE_EXTENSION);
    fs::write(
        &source,
        r#"
        fn run(n: int): void {
            var ids: array<int> = [42];
            loop (var i = 0; i < n; i = i + 1) { push(ids, i); }
            print(len(ids), ids[0], ids[len(ids) - 1]);
        }
        run(-1);
        run(0);
        run(5);
    "#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ky"))
        .env("CARGO_TARGET_DIR", &source)
        .env_remove("KYNA_PRECOMPILE_RUNTIME")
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
        let run = Command::new(&exe)
            .env("KYNA_DIAGNOSTIC_FORMAT", format)
            .output()
            .unwrap();
        assert!(run.status.success());
        assert_eq!(
            String::from_utf8(run.stdout)
                .unwrap()
                .lines()
                .collect::<Vec<_>>(),
            ["1 42 42", "1 42 42", "6 42 4"]
        );
    }
}
