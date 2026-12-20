use std::{fs, path::Path, process::Command};

#[test]
fn linked_runtime_frames_use_source_names_and_keep_original_locations() {
    let tmp = tempfile::tempdir().unwrap();
    let entry = tmp.path().join("main.ky");
    let lib = tmp.path().join("lib.ky");
    let source = r#"export fn fail_here():void { throw "invalid width"; }"#;
    fs::write(&lib, source).unwrap();
    fs::write(
        &entry,
        "include lib;\nfn check_width():void { lib.fail_here(); }\ncheck_width();",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&entry)
        .arg("--json")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    let d = &report["diagnostics"][0];
    assert_eq!(d["code"], "KVM2301");
    assert_eq!(d["range"]["bytes"]["start"], source.find("throw").unwrap());
    let frames = d["callFrames"].as_array().unwrap();
    assert_eq!(frames.len(), 3);
    for (frame, (name, file, line)) in frames.iter().zip([
        ("fail_here", "lib.ky", 1),
        ("check_width", "main.ky", 2),
        ("<module>", "main.ky", 3),
    ]) {
        assert_eq!(frame["function"], name);
        assert!(Path::new(frame["file"].as_str().unwrap()).ends_with(file));
        assert_eq!(frame["line"], line);
    }
}
