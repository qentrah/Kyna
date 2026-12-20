use std::{fs, process::Command};

#[test]
fn native_and_interactive_json_preserve_errors_and_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("data.json");
    let path = serde_json::to_string(&file).unwrap();
    let source = format!(
        r#"
const path = {path};
const maximum: u64 = jsonParse("18446744073709551615");
if (jsonStringify(maximum) != "18446744073709551615") {{ error("unsigned precision lost"); }}
const shared = jsonParse("{{\"z\":null,\"a\":\"猫\"}}");
writeJsonFile(path, [shared, shared]);
var cycle: array = [];
push(cycle, cycle);
var failures = "";
try {{ writeJsonFile(path, cycle); }} catch (e) {{ failures = failures + e.code; }}
try {{ jsonParse("[1,]"); }} catch (e) {{ failures = failures + e.code; }}
if (failures != "K5101K5100") {{ error(failures); }}
if (jsonStringify(readJsonFile(path)) != jsonStringify([shared, shared])) {{
    error("saved JSON changed");
}}
"#
    );
    let program = dir.path().join("main.ky");
    fs::write(&program, &source).unwrap();
    let expected = r#"[{"a":"猫","z":null},{"a":"猫","z":null}]"#;
    let run = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(&program)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
    fs::remove_file(&file).unwrap();
    kyna_sdk::Session::default().submit(&source).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
}
