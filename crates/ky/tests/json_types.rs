use std::{fs, process::Command};

const SHAPE: &str = r#"{"type":"object",fields:{name:{"type":"str"},alias:{"type":"str",optional:true},age:{"type":"int",nullable:true},scores:{"type":"array",items:{"type":"int"}}}}"#;

#[test]
fn literal_decoder_checks_only_the_matching_success_branch() {
    let init = format!(r#"const checked = json.decode("{{}}", {SHAPE});"#);
    let bad = format!("{init} if(checked.ok) {{print(checked.value.nmae);}}");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("miss.ky");
    fs::write(&file, &bad).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("check")
        .arg(file)
        .arg("--json")
        .output()
        .unwrap();
    assert!(!result.status.success());
    let output = [result.stdout, result.stderr].concat();
    let json: serde_json::Value = serde_json::from_slice(&output).unwrap();
    let bytes = &json["diagnostics"][0]["range"]["bytes"];
    assert_eq!(bytes["start"], bad.find("nmae").unwrap());
    assert_eq!(bytes["end"], bad.find("nmae").unwrap() + 4);

    for incorrect in [
        "n:int=checked.value.name",
        "s:str=checked.value.alias",
        "n:int=checked.value.age",
        "s:str=checked.value.scores[0]",
    ] {
        let source = format!("{init} if(checked.ok) {{const {incorrect};}}");
        assert!(kyna_sdk::check(&source).is_err(), "{source}");
    }
    for dynamic in [
        format!("const shape={SHAPE}; const checked=json.decode(\"{{}}\",shape); if(checked.ok){{print(checked.value.other);}}"),
        format!("{init} if(checked.ok){{const checked:any={{}};print(checked.value.other);}}"),
        format!("{init} if(!checked.ok){{print(checked.error.kind);}}"),
        format!("{init} if(checked.ok || true){{print(checked.value.other);}}"),
    ] {kyna_sdk::check(&dynamic).unwrap();}
}

#[test]
fn decoded_fields_keep_runtime_null_and_failure_behavior() {
    let source = r#"
fn read(input:str):void {
    const checked = json.decode(input, {"type":"object",fields:{name:{"type":"str"},alias:{"type":"str",optional:true},age:{"type":"int",nullable:true},scores:{"type":"array",items:{"type":"int"}}}});
    if (checked.ok) {
        const name:str = checked.value.name;
        const alias:str? = checked.value.alias;
        const age:int? = checked.value.age;
        print(name,alias,age,checked.value.scores[0]+1);
    } else {print(checked.error.kind);}
}
read("{\"name\":\"Ada\",\"age\":null,\"scores\":[2]}");
read("bad");
"#;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("typed.ky");
    fs::write(&file, source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(file)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        ["Ada null null 3", "malformed_json"]
    );
}
