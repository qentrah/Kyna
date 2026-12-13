use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn editor_type_query_uses_the_buffer_and_keeps_error_protocol() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("main.ky");
    let library = dir.path().join("lib.ky");
    fs::write(&main, "different from editor").unwrap();
    fs::write(&library, "export const initial = 2;").unwrap();
    let overlay = dir.path().join("sources.toml");
    fs::write(
        &overlay,
        format!(
            "[[source]]\npath = {}\ncontent = \"export const initial = 'a';\"\n",
            serde_json::to_string(&library).unwrap()
        ),
    )
    .unwrap();
    let query = |source: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
            .args(["check", "-", "--types", "--json", "--source-name"])
            .arg(&main)
            .arg("--source-overlay")
            .arg(&overlay)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(source.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    let source = "include lib; print(\"😀\", lib.initial);";
    let out = query(source);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["schema"], "kyna.types/v1");
    let ids = json["identifiers"].as_array().unwrap();
    assert_eq!(ids.len(), 1);
    assert_eq!(ids[0]["type"], "char");
    assert_eq!(ids[0]["start"], source.find("initial").unwrap());
    assert_eq!(
        ids[0]["declaration"]["file"],
        library.canonicalize().unwrap().to_string_lossy().as_ref()
    );
    let fail = query("const bad: str = 1;");
    assert!(!fail.status.success());
    assert!(fail.stdout.is_empty());
    let json: serde_json::Value = serde_json::from_slice(&fail.stderr).unwrap();
    assert_eq!(json["diagnostics"][0]["code"], "KSEM1505");
}
