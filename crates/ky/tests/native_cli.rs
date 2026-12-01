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
