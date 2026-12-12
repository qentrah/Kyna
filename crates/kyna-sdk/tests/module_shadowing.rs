use kyna_sdk::modules::{ModuleOptions, ModuleProgram};
use std::{fs, process::Command};

#[test]
fn imported_names_yield_to_lexical_value_bindings() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("lib.ky"),
        "export type Number = int; export fn twice(n:int):int { return n * 2; }",
    )
    .unwrap();
    // Link the fixture as a dependency to exercise both cache creation and reuse.
    let source = r#"
        import { twice } from "./lib.ky";
        import * as numbers from "./lib.ky";
        fn first(twice:int):int { return twice; }
        fn second():int {
            var twice = twice(4);
            twice = twice + 1;
            return twice;
        }
        fn third():int {
            var result = 0;
            loop (var twice = 0; twice < 3; twice = twice + 1) { result = result + twice; }
            return result + twice(2);
        }
        fn fourth():int {
            fn twice(x:int):int { return x + 10; }
            return twice(1);
        }
        fn fifth(numbers:int):int { var result:numbers.Number=numbers+1; return result; }
        fn handled():int { try {error("caught");} catch(numbers){print(numbers);} return twice(4); }
        export fn verify():void {
            print(first(3), second(), third(), fourth(), fifth(5), twice(2), numbers.twice(3), handled());
        }
    "#;
    fs::write(root.path().join("cases.ky"), source).unwrap();
    let entry = root.path().join("main.ky");
    let text = r#"import { verify } from "./cases.ky"; verify();"#;
    fs::write(&entry, text).unwrap();
    for _ in 0..2 {
        let program = ModuleProgram::check(&entry, text, &ModuleOptions::default()).unwrap();
        program
            .with_executable(|path| {
                let output = Command::new(path).output().unwrap();
                assert!(output.status.success());
                assert_eq!(
                    String::from_utf8(output.stdout)
                        .unwrap()
                        .replace("\r\n", "\n")
                        .trim(),
                    "caught\n3 9 7 11 6 4 6 8"
                );
                Ok(())
            })
            .unwrap();
    }
}

#[test]
fn assignments_to_imports_remain_errors_after_inner_scopes() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("lib.ky"), "export var count = 1;").unwrap();
    for source in [
        r#"import {count} from "./lib.ky"; fn f(count:int):int {return count;} count = 2;"#,
        r#"import * as lib from "./lib.ky"; fn f(lib:int):int {return lib;} lib.count = 2;"#,
    ] {
        let entry = root.path().join("main.ky");
        fs::write(&entry, source).unwrap();
        let error = ModuleProgram::check(&entry, source, &ModuleOptions::default())
            .err()
            .unwrap();
        assert_eq!(error.diagnostic.code, "K4003");
    }
}

#[test]
fn first_assignment_keeps_linked_bindings_in_their_modules() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("lib.ky"),
        "count = 1; export { count }; export type Number = int; export fn next(): int { count = count + 1; return count; }",
    )
    .unwrap();
    let entry = root.path().join("main.ky");
    let source = r#"
        import {count as imported, next} from "./lib.ky";
        import * as lib from "./lib.ky";
        count = 10;
        fn local(): int {
            imported: lib.Number = imported + count;
            imported = imported + 10;
            return imported;
        }
        print(local(), next(), count, imported);
    "#;
    let program = ModuleProgram::check(&entry, source, &ModuleOptions::default()).unwrap();
    assert!(program
        .declarations()
        .iter()
        .any(|d| d.kind == "var" && d.name == "count"));
    program
        .with_executable(|path| {
            let output = Command::new(path).output().unwrap();
            assert!(output.status.success(), "{output:?}");
            assert_eq!(
                String::from_utf8(output.stdout).unwrap().trim(),
                "21 2 10 2"
            );
            Ok(())
        })
        .unwrap();

    for source in [
        r#"import {count} from "./lib.ky"; count: int = 2;"#,
        r#"import {count} from "./lib.ky"; count = 2;"#,
    ] {
        let error = ModuleProgram::check(&entry, source, &ModuleOptions::default())
            .err()
            .unwrap();
        assert_eq!(error.code, "K4003");
    }

    let source = r#"import {count} from "./lib.ky"; own = count;
own = "bad";"#;
    fs::write(&entry, source).unwrap();
    let options = ModuleOptions::default();
    let legacy = ModuleProgram::check(&entry, source, &options)
        .err()
        .unwrap();
    let kyna_sdk::Diagnostic {
        code,
        message,
        start,
        end,
        line,
        column,
    } = *legacy.diagnostic;
    assert_eq!(code, legacy.code);
    assert_eq!(&source[start..end], "own");
    assert_eq!((line, column), (2, 1));
    assert!(message.contains("binding initialized here"));

    let error = ModuleProgram::check_report(&entry, source, &options)
        .err()
        .unwrap();
    let origin = error.diagnostic.binding_origin.unwrap();
    assert_eq!(
        std::path::Path::new(&origin.file),
        entry.canonicalize().unwrap()
    );
    assert_eq!((origin.line, origin.column), (1, 33));
    assert_eq!(&source[origin.start..origin.end], "own");
}

#[test]
fn first_assignment_origin_maps_across_package_files() {
    let root = tempfile::tempdir().unwrap();
    let definition = root.path().join("a.ky");
    let update = root.path().join("b.ky");
    fs::write(&definition, "# state\ncount: int = 1;\n").unwrap();
    fs::write(&update, "# update\ncount = \"bad\";\n").unwrap();
    let error = ModuleProgram::check_report(root.path(), "", &ModuleOptions::default())
        .err()
        .unwrap();
    assert_eq!(error.file, update.canonicalize().unwrap());
    assert_eq!(error.diagnostic.start, 9);
    let origin = error.diagnostic.binding_origin.unwrap();
    assert_eq!(
        std::path::Path::new(&origin.file),
        definition.canonicalize().unwrap()
    );
    assert_eq!(
        (origin.line, origin.column, origin.start, origin.end),
        (2, 1, 8, 13)
    );
}

#[test]
fn inferred_class_field_names_are_local_to_the_member() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("values.ky"),
        "export var count = 7; export var total = 9;",
    )
    .unwrap();
    fs::write(
        root.path().join("counter.ky"),
        r#"
        import { count } from "./values.ky";
        import * as total from "./values.ky";
        export class Counter {
            public count = count;
            public static total = total.total;
            public fn initial(): int { return count; }
        }
        "#,
    )
    .unwrap();
    let entry = root.path().join("main.ky");
    let source = r#"
        import { Counter } from "./counter.ky";
        counter = new Counter();
        print(counter.count, Counter.total, counter.initial());
    "#;
    fs::write(&entry, source).unwrap();
    for _ in 0..2 {
        let program = ModuleProgram::check(&entry, source, &ModuleOptions::default()).unwrap();
        program
            .with_executable(|path| {
                let output = Command::new(path).output().unwrap();
                assert!(output.status.success(), "{output:?}");
                assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "7 9 7");
                Ok(())
            })
            .unwrap();
    }
}

#[test]
fn entry_tokens_preserve_operator_spans_and_declarations() {
    let root = tempfile::tempdir().unwrap();
    let entry = root.path().join("main.ky");
    fs::write(root.path().join("lib.ky"), "export const x=1;").unwrap();
    let source = "/* π */ import * as lib from \"./lib.ky\";\r\nexport fn ok():bool {return lib.x>=1&&lib.x!=2;}";
    let program = ModuleProgram::check(&entry, source, &ModuleOptions::default()).unwrap();
    let decls = program.declarations();
    assert_eq!(decls.len(), 2);
    assert_eq!(decls[0].name, "lib");
    assert_eq!(decls[0].offset, source.find("import").unwrap());
    assert_eq!(decls[1].name, "ok");
    assert!(decls[1].exported);
    assert_eq!((decls[1].line, decls[1].column), (2, 11));
    assert_eq!(decls[1].offset, source.find("ok").unwrap());

    let bad = source.replace("&&", "&");
    let err = ModuleProgram::check(&entry, &bad, &ModuleOptions::default())
        .err()
        .unwrap();
    assert_eq!(err.code, "K1006");
    assert_eq!(err.diagnostic.start, bad.find('&').unwrap());
    assert_eq!(err.diagnostic.end, err.diagnostic.start + 1);
}

#[test]
fn native_error_uses_the_original_package_member_and_byte_offset() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("a.ky"), "fn zero():int {return 0;}\n").unwrap();
    let member = root.path().join("b.ky");
    let source = "# π\nprint(5 % zero());\n";
    fs::write(&member, source).unwrap();
    let program = ModuleProgram::check(root.path(), "", &ModuleOptions::default()).unwrap();
    program
        .with_executable(|exe| {
            let output = Command::new(exe)
                .env("KYNA_DIAGNOSTIC_FORMAT", "json")
                .output()
                .unwrap();
            assert!(!output.status.success());
            let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
            let d = &report["diagnostics"][0];
            assert_eq!(d["file"], member.canonicalize().unwrap().to_str().unwrap());
            assert_eq!(d["range"]["bytes"]["start"], source.find('%').unwrap());
            assert_eq!(d["range"]["start"]["line"], 2);
            Ok(())
        })
        .unwrap();
}
