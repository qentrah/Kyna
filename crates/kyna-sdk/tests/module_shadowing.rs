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
