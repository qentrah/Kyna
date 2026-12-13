use kyna_sdk::{build, check, check_detailed, Session};
use std::process::Command;

fn rejects(source: &str, code: &str, token: &str) -> String {
    let diagnostic = check_detailed(source).unwrap_err();
    assert_eq!(diagnostic.code, code, "{source}: {diagnostic}");
    assert_eq!(&source[diagnostic.start..diagnostic.end], token, "{source}");
    diagnostic.message
}

#[test]
fn instance_contracts_require_public_instance_fields() {
    for modifiers in ["private", "protected", "public static"] {
        let declaration =
            format!("intf Named {{ name: str; }} class User {{ {modifiers} name: str; }}");
        rejects(
            &format!("{declaration} const user: Named = new User();"),
            "KSEM1506",
            "user",
        );
        rejects(
            &declaration.replace("class User", "class User implements Named"),
            "KSEM1506",
            "Named",
        );
    }
    check("intf Named { name: str; } class User { public name: str; } class Admin extends User implements Named {}").unwrap();
}

#[test]
fn bound_methods_keep_their_call_signatures() {
    let prefix =
        "class A { public func plus(x: int): int { return x + 1; } } const f = new A().plus;";
    rejects(&format!("{prefix} f(false);"), "KSEM1202", "false");
    rejects(&format!("{prefix} f();"), "KSEM1201", ")");
    rejects(
        &format!("{prefix} const bad: str = f(1);"),
        "KSEM1505",
        "bad",
    );
    check(&format!("{prefix} const ok: int = f(1);")).unwrap();
}

#[test]
fn declarations_cannot_erase_an_existing_type_contract() {
    for source in [
        "class User {} type User = int;",
        "type User = int; intf User {}",
    ] {
        rejects(source, "KSEM1102", "User");
    }
    rejects("intf A extends Missing<int> {}", "KSEM1506", "Missing");
    rejects("intf A { n: int; n: str; }", "KSEM1102", "n");
    rejects("intf A { n(): int; n: str; }", "KSEM1102", "n");
    rejects(
        "intf A { n: int; } intf B extends A { n: str; }",
        "KSEM1102",
        "n",
    );
    rejects(
        "intf A<T> { n: T; } intf B extends A<int>, A<str> {}",
        "KSEM1506",
        "A",
    );
    check("intf Root { n: int; } intf L extends Root {} intf R extends Root {} intf Both extends L, R {} const ok: Both = {n: 1};").unwrap();
}

#[test]
fn nested_contract_errors_identify_the_member_and_both_types() {
    let message = rejects("intf Health { status: str; } intf Response { body: Health; } const response: Response = {body: {status: 42}};", "KSEM1506", "response");
    assert_eq!(
        message,
        "in field 'body', field 'status' expected str, found int"
    );
}

#[test]
fn arrow_contracts_are_checked_like_named_functions() {
    rejects(
        "const invalid = (x: int): int => { return false; };",
        "KSEM1507",
        "return",
    );
    rejects("const f = (x: int, x: str) => {};", "KSEM1104", "x");
    rejects(
        "const f = (x: int): int => { if (x > 0) { return x; } };",
        "K0000",
        "(",
    );
    rejects(
        "const f = (x: int): int => { return x; }; f(false);",
        "KSEM1202",
        "false",
    );
}

#[test]
fn arrow_captures_and_bound_calls_work_natively_and_interactively() {
    let source = r#"
        func offset(n: int): fn(int): int {
            return (x: int): int => { return n + x; };
        }
        class Scale { public fn double(n: int): int { return n * 2; } }
        const twice: func(int): int = new Scale().double;
        const compute = offset(1);
        const answer: int = twice(compute(20));
        const read: func = (): int => { return answer; };
        if (read() != 42) { throw "wrong result"; }
    "#;
    let mut session = Session::default();
    session.submit(source).unwrap();
    assert!(session.submit("twice(false);").is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join(format!("arrows{}", std::env::consts::EXE_SUFFIX));
    build(source, &path).unwrap();
    let output = Command::new(path).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn nested_arrow_returns_do_not_change_the_outer_result() {
    check(
        "fn outer() { const f: func = (n: int): int => { return n + 1; }; print(f(1)); } outer();",
    )
    .unwrap();
}

#[test]
fn arrow_parameters_shadow_imports_inside_the_body_only() {
    use kyna_sdk::modules::{ModuleOptions, ModuleProgram};
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("util.ky"),
        "export fn add(x:int):int {return x + 1;}",
    )
    .unwrap();
    let entry = dir.path().join("main.ky");
    let source = r#"import { add } from "./util.ky";
        const local = (add: int): int => { return add + 1; };
        const answer: int = add(local(40));"#;
    std::fs::write(&entry, source).unwrap();
    ModuleProgram::check(&entry, source, &ModuleOptions::default()).unwrap();
}

#[test]
fn bad_arguments_point_at_the_offending_value() {
    for source in [
        "fn sum(a: int, b: int): int { return a+b; } sum(1, false);",
        "const sum = (a: int, b: int): int => { return a+b; }; sum(1, false);",
        "class A { public fn f(a: int, b: int) {} } new A().f(1, false);",
        "class A { public init(a: int, b: int) {} } new A(1, false);",
    ] {
        rejects(source, "KSEM1202", "false");
    }
}

#[test]
fn initialized_fields_keep_their_type_on_reads() {
    rejects(
        "class C { public n: int = 1; } const bad: str = new C().n;",
        "KSEM1505",
        "bad",
    );
    rejects(
        "class C { public static n: int = 1; } const bad: str = C.n;",
        "KSEM1505",
        "bad",
    );
    Session::default().submit("class C { public n: int = 1; public static m: int = 2; } const c = new C(); c.n = 3; C.m = 4; if (c.n + C.m != 7) { throw 0; }").unwrap();
}

#[test]
fn fields_without_initializers_check_nonnullable_destinations() {
    let prefix = "class Sample { public n: int; } const item = new Sample();";
    rejects(
        &format!("{prefix} const label: str = item.n;"),
        "KSEM1505",
        "label",
    );
    rejects(
        &format!("{prefix} fn log(s: str): void {{}} log(item.n);"),
        "KSEM1202",
        "item",
    );
    let source = format!("{prefix} const missing: int? = item.n; if (missing != null) {{ throw 0; }} item.n = 42; const answer: int = item.n; if (answer != 42) {{ throw 0; }}");
    Session::default().submit(&source).unwrap();
    assert!(kyna_sdk::run(&source, &[]).unwrap().success());
}

#[test]
fn indexed_interfaces_check_fields_reads_and_writes() {
    rejects("intf Wrong { [key: int]: str; }", "KSEM2403", "Wrong");
    rejects(
        "intf Conflict { [a: str]: int; [b: str]: str; }",
        "KSEM1506",
        "Conflict",
    );
    let prefix = "intf Map<T> { [key: str]: T; } intf Counts extends Map<int> {}";
    rejects(
        &format!("{prefix} const counts: Counts = {{x: false}};"),
        "KSEM1506",
        "counts",
    );
    let setup = format!("{prefix} const counts: Counts = {{x: 1}};");
    rejects(
        &format!(r#"{setup} const bad: str = counts["x"];"#),
        "KSEM1505",
        "bad",
    );
    assert!(check(&format!(r#"{setup} counts["x"] = false;"#)).is_err());
    let source = format!(r#"{setup} counts["x"] = 42; if (counts["x"] != 42) {{ throw 0; }}"#);
    Session::default().submit(&source).unwrap();
    assert!(kyna_sdk::run(&source, &[]).unwrap().success());
    rejects(
        "intf Callable { (x: int): str; } class Empty implements Callable {}",
        "KSEM1506",
        "Callable",
    );
    rejects(
        &format!("{prefix} class Secret implements Counts {{ private x: int = 1; }}"),
        "KSEM1506",
        "Counts",
    );
}
