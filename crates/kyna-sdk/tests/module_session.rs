use kyna_sdk::modules::{ModuleOptions, ModuleReport, ModuleSession, ModuleSessionError};
use std::fs;

fn rejected(session: &mut ModuleSession, input: &str) -> ModuleReport {
    match session.submit(input) {
        Err(ModuleSessionError::Check(error)) => error,
        other => panic!("expected a check failure, got {other:?}"),
    }
}

#[test]
fn new_imports_preserve_old_globals_closures_and_module_instances() {
    let root = tempfile::tempdir().unwrap();
    let numbers = root.path().join("numbers.kyna");
    fs::write(
        &numbers,
        r#"
        var n = 0;
        export fn next(): int { n = n + 1; return n; }
        fn secret(): int { return n; }
    "#,
    )
    .unwrap();
    fs::write(
        root.path().join("more.kyna"),
        "include numbers; export fn read(): int { return numbers.next(); }",
    )
    .unwrap();
    let mut session = ModuleSession::new(&root.path().join("session.ky"), ModuleOptions::default());
    session
        .submit("var n = 40; fn wrap():fn():int {fn f():int {return n;} return f;} const read = wrap();")
        .unwrap();
    session.submit("include numbers").unwrap();
    session
        .submit("if (numbers.next() != 1) {throw 1;}")
        .unwrap();
    session.submit("include more;").unwrap();
    session
        .submit("import {next} from \"./numbers.kyna\"")
        .unwrap();
    session
        .submit("n = n + 2; if (read() != 42 || more.read() != 2 || next() != 3) {throw 2;}")
        .unwrap();
    let private = "numbers.secret();";
    let error = rejected(&mut session, private);
    assert_eq!(error.code, "K4004");
    assert_eq!(
        &private[error.diagnostic.start..error.diagnostic.end],
        "secret"
    );
    assert_eq!(rejected(&mut session, "include missing").code, "K4001");
    assert_eq!(rejected(&mut session, "include numbers;").code, "K4003");
    session
        .submit("if (numbers.next() != 4) {throw 3;}")
        .unwrap();
    fs::write(&numbers, "export fn next(): int { return 99; }").unwrap();
    session
        .submit("if (numbers.next() != 5) {throw 4;}")
        .unwrap();
    session.reset();
    session
        .submit("include numbers; if (numbers.next() != 99) {throw 5;}")
        .unwrap();
}

#[test]
fn type_only_imports_delay_initializers_and_declarations_never_run() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("api.ky"),
        "export type Count = int; var hits=0; export fn next():Count {hits=hits+1;return hits;}",
    )
    .unwrap();
    fs::write(
        root.path().join("schema.kyna.d"),
        "throw 999; export type Value = int;",
    )
    .unwrap();
    let mut session = ModuleSession::new(&root.path().join("session.ky"), ModuleOptions::default());
    session
        .submit("import type { Count } from \"api.ky\"; include schema;")
        .unwrap();
    session
        .submit("const count: Count = 10; const typed: schema.Value = count;")
        .unwrap();
    session.submit("include api;").unwrap();
    session
        .submit("if (api.next() != 1 || typed != 10) {throw 42;}")
        .unwrap();
    session.submit("if (api.next() != 2) {throw 43;}").unwrap();
}

#[test]
fn failed_submissions_preserve_types_and_map_errors_to_original_text() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("api.kyna");
    let entry = root.path().join("session.ky");
    let mut session = ModuleSession::new(&entry, ModuleOptions::default());
    session.submit("const local = 42;").unwrap();
    fs::write(&path, "export fn read(): int { return local; }").unwrap();
    assert_eq!(
        rejected(&mut session, "include api;").file,
        path.canonicalize().unwrap()
    );
    let bad = "export fn read(): int {\n  return false;\n}";
    fs::write(&path, bad).unwrap();
    let error = rejected(&mut session, "include api;");
    assert_eq!(error.file, path.canonicalize().unwrap());
    assert_eq!(error.diagnostic.line, 2);
    assert_eq!(&bad[error.diagnostic.start..error.diagnostic.end], "false");
    fs::write(&path, "export fn read(n:int): int { return n; }").unwrap();
    let bad = "include api;\nconst result = api.read(false);";
    let error = rejected(&mut session, bad);
    assert_eq!(
        error.file,
        root.path().canonicalize().unwrap().join("session.ky")
    );
    assert_eq!(error.code, "KSEM1202");
    assert_eq!(error.diagnostic.line, 2);
    assert_eq!(&bad[error.diagnostic.start..error.diagnostic.end], "false");
    session
        .submit("include api; const result = api.read(local);")
        .unwrap();
    session.submit("if (result != 42) {throw 3;}").unwrap();
}

#[test]
fn implicit_terminators_apply_to_prompt_input_only() {
    let root = tempfile::tempdir().unwrap();
    let mut session = ModuleSession::new(&root.path().join("session.ky"), ModuleOptions::default());
    let module = root.path().join("invalid.ky");
    fs::write(&module, "export const answer = 42\n").unwrap();
    let error = rejected(&mut session, "include invalid");
    assert_eq!(error.file, module.canonicalize().unwrap());
    assert_eq!(error.diagnostic.line, 2);
    fs::write(&module, "const fixed = 1; fixed = 2;").unwrap();
    let error = rejected(&mut session, "include invalid;");
    assert!(
        error
            .diagnostic
            .message
            .contains("immutable binding 'fixed'"),
        "{error}"
    );
    session.submit("const fixed = 1").unwrap();
    let error = rejected(&mut session, "fixed = 2");
    assert!(
        error
            .diagnostic
            .message
            .contains("immutable binding 'fixed'"),
        "{error}"
    );
}

#[test]
fn call_error_points_at_the_invalid_argument_in_a_plain_submission() {
    let root = tempfile::tempdir().unwrap();
    let mut session = ModuleSession::new(&root.path().join("session.ky"), ModuleOptions::default());
    session.submit("fn read(n:int):int{return n;}").unwrap();
    let input = "print(read(false));";
    let error = rejected(&mut session, input);
    assert_eq!(error.code, "KSEM1202");
    assert_eq!(
        &input[error.diagnostic.start..error.diagnostic.end],
        "false"
    );
}

#[test]
fn typed_collections_and_initializer_retry_through_module_session() {
    let root = tempfile::tempdir().unwrap();
    let mut session = ModuleSession::new(&root.path().join("session.ky"), ModuleOptions::default());
    session.submit("const raw:any = \"oops\";").unwrap();
    assert!(matches!(
        session.submit("const before=7; const v:int=raw;"),
        Err(ModuleSessionError::Runtime(_))
    ));
    session
        .submit("const v:int=42; if(before!=7 || v!=42 || raw!=\"oops\"){throw 1;}")
        .unwrap();
    rejected(&mut session, "const v=1;");
    session
        .submit("const xs:array<int> = unique([1,1,2]);")
        .unwrap();
    rejected(&mut session, "const n:int = pop(xs);");
    rejected(
        &mut session,
        "fn bad(s:str):bool{return true;} print(any(xs,bad));",
    );
    rejected(
        &mut session,
        "intf C { [k:str]:int; } const c:C = {x: false};",
    );
    rejected(&mut session, "fn test():int{ var n:int?=1; fn clear():void{n=null;} if(n==null){return 0;} clear(); return n; }");
    session
        .submit("const n:int? = pop(xs); if(n!=2){throw 2;}")
        .unwrap();
}
