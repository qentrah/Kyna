//! Rebuilding a service application must pick up edits to its imports.
use std::{fs, process::Command};

#[test]
fn service_builds_follow_import_edits_and_mode_changes() {
    let root = tempfile::tempdir().unwrap();
    let main = root.path().join("main.ky");
    let module = root.path().join("numbers.ky");
    fs::write(
        &main,
        r#"import { answer } from "./numbers.ky";
print(jsonStringify([answer()]));"#,
    )
    .unwrap();

    // Record the actual Cargo arguments as well as checking the output.
    #[cfg(unix)]
    let proxy = {
        use std::os::unix::fs::PermissionsExt;
        let path = root.path().join("cargo-proxy");
        fs::write(
            &path,
            r#"#!/bin/sh
printf '%s\n' "$@" > "$KY_TEST_ARGS"
exec "$KY_TEST_CARGO" "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    };

    for (mode, value) in [
        (None, 11),
        (Some("1"), 22),
        (Some("1"), 33),
        (Some("0"), 44),
    ] {
        fs::write(
            &module,
            format!("export fn answer(): int {{ return {value}; }}"),
        )
        .unwrap();
        let mut ky = Command::new(env!("CARGO_BIN_EXE_ky"));
        ky.arg("run").arg(&main).env_remove("KYNA_INCREMENTAL");
        if let Some(mode) = mode {
            ky.env("KYNA_INCREMENTAL", mode);
        }
        #[cfg(unix)]
        ky.env("CARGO", &proxy)
            .env(
                "KY_TEST_CARGO",
                std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
            )
            .env("KY_TEST_ARGS", root.path().join("args"));
        let output = ky.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        #[cfg(unix)]
        {
            let args = fs::read_to_string(root.path().join("args")).unwrap();
            let flags = args.split_once("--\n").unwrap().1;
            assert_eq!(
                flags.lines().any(|s| s.starts_with("incremental=")),
                mode == Some("1")
            );
        }
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("[{value}]")
        );
    }
}
