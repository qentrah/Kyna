use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn prepared_decoder_keeps_its_snapshot_in_native_and_repl() {
    let program = r#"
const field = {"type":"str", minLength:1, maxLength:2};
const shape = {"type":"object",fields:{name:field}};
const validator = json.prepare(shape);
const body = "{\"name\":\"é🙂\"}";
field.maxLength = 1;
print(validator.decode(body).value.name, json.decode(body,shape).error.kind);
print(validator.decode("{\"name\":\"\"}").error.path);
print(validator.decode("[").error.kind);
print(json.prepare({"type":"bogus"}).decode("0").error.kind);
"#;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("prepared.ky");
    fs::write(&file, program).unwrap();
    let cli = env!("CARGO_BIN_EXE_ky");
    let native = Command::new(cli).arg("run").arg(file).output().unwrap();
    let mut repl = Command::new(cli)
        .arg("repl")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    repl.stdin
        .take()
        .unwrap()
        .write_all(program.as_bytes())
        .unwrap();
    for (index, result) in [native, repl.wait_with_output().unwrap()]
        .iter()
        .enumerate()
    {
        assert!(
            result.status.success() && result.stderr.is_empty(),
            "{result:?}"
        );
        let text = String::from_utf8_lossy(&result.stdout).replace(">> ", "");
        assert_eq!(
            text.lines()
                .skip(index)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>(),
            [
                "é🙂 string_length",
                "name",
                "malformed_json",
                "invalid_shape"
            ]
        );
    }
}
