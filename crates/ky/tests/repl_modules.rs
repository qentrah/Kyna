use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn repl_resolves_project_modules_and_keeps_running_after_errors() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    fs::create_dir(path.join("src")).unwrap();
    fs::create_dir(path.join("lib")).unwrap();
    fs::create_dir(path.join("custom")).unwrap();
    fs::write(
        path.join("kyna.toml"),
        "[project]\nname='app'\nentry='src/main.kyna'\n[dependencies]\nsdk={path='lib'}\nremote={git='https://example.invalid/remote.git'}\n",
    )
    .unwrap();
    // Stage a locked package exactly where ky install stores a Git checkout.
    let revision = "a".repeat(40);
    let installed = path.join(".kyna/git/remote").join(&revision);
    fs::create_dir_all(&installed).unwrap();
    fs::write(path.join("kyna.lock"), format!("[[package]]\nname='remote'\nsource='git+https://example.invalid/remote.git'\nrevision='{revision}'\n")).unwrap();
    fs::write(installed.join("kyna.toml"), "[project]\nentry='main.ky'\n").unwrap();
    fs::write(installed.join("main.ky"), "export const loaded = 9;").unwrap();
    fs::write(path.join("src/main.kyna"), "throw 42;").unwrap();
    fs::write(
        path.join("src/numbers.kyna"),
        r#"print("initialized"); export fn twice(n:int):int {return n*2;} fn secret():void {}"#,
    )
    .unwrap();
    fs::write(
        path.join("lib/kyna.toml"),
        "[project]\nname='sdk'\nentry='sdk.ky'\n",
    )
    .unwrap();
    fs::write(path.join("lib/sdk.ky"), "export const answer = 21;").unwrap();
    fs::write(path.join("custom/tool.ky"), "export const value = 3;").unwrap();
    fs::write(path.join("broken.ky"), "\nconst bad: int = false;").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(path)
        .args(["repl", "--no-interactive", "--module-path", "custom"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"include numbers
include sdk;
include remote;
include tool;
include os;
print("output", numbers.twice(sdk.answer), tool.value, remote.loaded, os.name() == osName())
include "./src/numbers.kyna" as again;
numbers.secret()
include missing;
include broken;
print("still running", again.twice(21))
:reset
include numbers
print("after reset", numbers.twice(21))
:quit
"#,
        )
        .unwrap();
    let result = child.wait_with_output().unwrap();
    let out = String::from_utf8(result.stdout).unwrap();
    let err = String::from_utf8(result.stderr).unwrap();
    assert!(result.status.success(), "{err}");
    assert_eq!(out.matches("initialized").count(), 2, "{out} {err}");
    for line in ["output 42 3 9 true", "still running 42", "after reset 42"] {
        assert!(out.contains(line), "{out} {err}");
    }
    for issue in [
        "1:9: module does not export 'secret'",
        "1:9: package 'missing' is not declared",
        "broken.ky:2:7: expected int, found bool",
    ] {
        assert!(err.contains(issue), "{err}");
    }
    assert_eq!(err.lines().count(), 3, "{err}");
}
