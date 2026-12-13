use kyna_sdk::{
    modules::{ModuleOptions, ModuleProgram},
    Session,
};
use std::{fs, process::Command};

#[test]
fn includes_link_once_and_prefer_standard_namespaces_for_bare_names() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("os.kyna"),
        r#"export fn name():str {return "local";}"#,
    )
    .unwrap();
    fs::write(
        root.path().join("tools.ky"),
        r#"print("init"); export fn twice(n:int):int {return n*2;}"#,
    )
    .unwrap();
    let text = r#"
        include os;
        include tools;
        include "./os.kyna" as local;
        include "./tools.ky" as helper;
        import {twice} from "./tools.ky";
        print(os.name() == osName(), local.name(), tools.twice(2), helper.twice(3), twice(4));
    "#;
    let entry = root.path().join("main.ky");
    let app = ModuleProgram::check(&entry, text, &ModuleOptions::default()).unwrap();
    assert_eq!(
        app.declarations()
            .iter()
            .filter(|d| d.kind == "include")
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>(),
        ["os", "tools", "local", "helper"]
    );
    app.with_executable(|path| {
        let output = Command::new(path).output().unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8(output.stdout)
                .unwrap()
                .replace("\r\n", "\n")
                .trim(),
            "init\ntrue local 4 6 8"
        );
        Ok(())
    })
    .unwrap();
}

#[test]
fn included_dependencies_keep_module_checks_and_source_spans() {
    let root = tempfile::tempdir().unwrap();
    let entry = root.path().join("main.ky");
    fs::write(
        root.path().join("numbers.ky"),
        "export fn twice(n:int):int {return n*2;}",
    )
    .unwrap();
    let check = |source| ModuleProgram::check(&entry, source, &ModuleOptions::default());
    check(r#"include "./numbers.ky"; print(numbers.twice(2));"#).unwrap();
    check("fn include(x:int):int {return x;} print(include(1));").unwrap();
    for (text, code, span) in [
        ("include unknown;", "K4001", "unknown"),
        ("include os; include os;", "K4003", "include"),
        ("include os; const os = 1;", "K4003", "os"),
        (
            "include numbers; print(numbers.secret());",
            "K4004",
            "secret",
        ),
        ("include os; print(os.unknown());", "KSEM2404", "unknown"),
        ("include os", "K2000", "include"),
        (r#"include "./foo-bar.ky";"#, "K2000", "include"),
    ] {
        let error = check(text).err().unwrap();
        assert_eq!(error.code, code, "{text}");
        assert_eq!(&text[error.diagnostic.start..error.diagnostic.end], span);
    }
    assert!(check("include numbers; numbers.twice(false);").is_err());
}

#[test]
fn standard_includes_work_in_standalone_and_interactive_sources() {
    kyna_sdk::check("include os; const name:str = os.name();").unwrap();
    for text in [
        "include os; include os;",
        "include os; const os = 1;",
        "const os = 1; include os;",
    ] {
        assert_eq!(kyna_sdk::check_detailed(text).unwrap_err().code, "K4003");
    }
    let mut session = Session::default();
    session.submit("include os").unwrap();
    session.submit("const host:str = os.name();").unwrap();
    assert!(session.submit("include missing;").is_err());
    session
        .submit("const arch:str = os.architecture();")
        .unwrap();
}
