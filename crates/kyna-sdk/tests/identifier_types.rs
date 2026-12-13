use kyna_sdk::modules::{canonical, ModuleOptions, ModuleProgram};
use std::fs;

#[test]
fn locations_follow_shadowing_captures_assignments_and_inferred_types() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.ky");
    let source = r#"
        fn first(letter: char): char {
            var outer = 42;
            if (true) { const outer = 3.5; print(outer); }
            const get = (): int => { return outer; };
            outer = get();
            return letter;
        }
        const option: int? = null;
        const either: int | null = null;
        const items = [1, 2];
        const mixed = if (true) {1} else {1.5};
        print(option, either, items, mixed);
    "#;
    let program =
        ModuleProgram::check_with_types(&file, source, &ModuleOptions::default()).unwrap();
    for (use_site, declaration, ty) in [
        ("letter;", "letter:", "char"),
        ("outer);", "outer = 3.5", "float"),
        ("outer;", "outer = 42", "int"),
        ("outer = get", "outer = 42", "int"),
        ("get();", "get =", "fn(): int"),
        ("option,", "option:", "int?"),
        ("either,", "either:", "int | null"),
        ("items,", "items =", "array<int>"),
        ("mixed);", "mixed =", "num"),
    ] {
        let pos = source.find(use_site).unwrap();
        let info = program.type_at(&file, pos + 1).unwrap();
        assert_eq!(info.type_name, ty, "{use_site}");
        assert_eq!(info.location.start, pos);
        assert_eq!(info.declaration.start, source.find(declaration).unwrap());
        assert!(program.type_at(&file, info.location.end).is_none());
    }
    let ordinary = ModuleProgram::check(&file, source, &ModuleOptions::default()).unwrap();
    assert!(ordinary.identifier_types().is_empty());
    assert_eq!(ordinary.hir(), program.hir());
}

#[test]
fn imported_uses_retain_original_byte_ranges_on_cold_and_warm_checks() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.ky");
    let library = dir.path().join("library.kyna");
    let lib = "export const size = 2;\nexport fn half(n: int) { return n / 2; }";
    fs::write(&library, lib).unwrap();
    let source = r#"import {size as alias} from "./library.kyna";
        include library;
        print("猫", alias, library.size, library.
            half(alias));"#;
    for _ in 0..2 {
        let program =
            ModuleProgram::check_with_types(&file, source, &ModuleOptions::default()).unwrap();
        for (word, original, ty) in [
            ("alias,", "size", "int"),
            ("size,", "size", "int"),
            ("half(", "half", "fn(int): float"),
        ] {
            let pos = source.rfind(word).unwrap();
            let info = program.type_at(&file, pos).unwrap();
            assert_eq!(info.type_name, ty);
            assert_eq!(
                &source[info.location.start..info.location.end],
                &word[..word.len() - 1]
            );
            assert_eq!(info.location.line, 1 + source[..pos].matches('\n').count());
            assert_eq!(
                info.location.column,
                1 + source[..pos].rsplit('\n').next().unwrap().len()
            );
            assert_eq!(info.declaration.file, canonical(&library).to_string_lossy());
            assert_eq!(info.declaration.start, lib.find(original).unwrap());
        }
        assert!(program
            .type_at(&file, source.rfind("library.").unwrap())
            .is_none());
    }
}

#[test]
fn class_and_generic_types_do_not_leak_linked_symbols() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.ky");
    let source = r#"
        include os;
        class Host { public name: str = "local"; }
        intf Pair<T> { item: T; }
        const host = new Host();
        const pair: Pair<int> = {item: 1};
        print(host, pair);
    "#;
    let program =
        ModuleProgram::check_with_types(&file, source, &ModuleOptions::default()).unwrap();
    for (name, ty) in [("host", "Host"), ("pair", "Pair<int>")] {
        let info = program.type_at(&file, source.rfind(name).unwrap()).unwrap();
        assert_eq!(info.type_name, ty);
    }
}
