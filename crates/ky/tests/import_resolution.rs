use kyna_sdk::modules::{canonical, ModuleOptions, ModuleProgram};
use serde_json::json;
use std::{
    collections::HashMap,
    fs,
    path::Path,
    process::{Command, Output},
};

#[test]
fn cli_and_sdk_agree_on_import_candidates_and_source_ranges() {
    let temp = tempfile::tempdir().unwrap();
    let root = canonical(temp.path());
    let app = root.join("app");
    let dependency = root.join("dependency");
    let first = root.join("first");
    let second = root.join("second");
    for dir in [&app, &dependency, &first, &second] {
        fs::create_dir(dir).unwrap();
    }
    fs::write(
        app.join("kyna.toml"),
        "[project]\nentry = 'main.ky'\n[dependencies]\nshared = { path = '../dependency' }\n",
    )
    .unwrap();
    fs::write(
        dependency.join("kyna.toml"),
        "[project]\nentry = 'public.ky'\n",
    )
    .unwrap();
    let module = |file: &Path, value| {
        fs::write(
            file,
            format!("print({value}); export const value = {value};"),
        )
        .unwrap();
    };
    module(&app.join("shared.ky"), 1);
    module(&dependency.join("public.ky"), 2);
    module(&first.join("shared.ky"), 3);
    module(&second.join("shared.ky"), 4);
    module(&first.join("fallback.ky"), 5);

    // Repeat the first root with a different spelling to exercise canonical deduplication.
    let options = ModuleOptions {
        paths: vec![first.clone(), second.clone(), second.join("../first")],
        ..Default::default()
    };
    let packages = HashMap::from([("shared".to_owned(), Some(dependency.clone()))]);
    let main = app.join("main.ky");
    let cli = |command: &str, file: &Path| {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_ky"));
        cli.current_dir(&root).arg(command).arg(file).arg("--json");
        for path in &options.paths {
            cli.arg("--module-path").arg(path);
        }
        cli.output().unwrap()
    };
    let success = |output: Output| {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };

    let absolute = temp.path().join("second/shared.ky");
    let absolute = absolute.to_str().unwrap().replace('\\', "/");
    let source = format!(
        r#"import {{ value as dependency }} from "shared";
import {{ value as local }} from "./shared.ky";
import {{ value as duplicate }} from "./shared";
import {{ value as member }} from "shared/public.ky";
import {{ value as first }} from "../first/shared.ky";
import {{ value as second }} from "{absolute}";
import {{ value as unique }} from "fallback.ky";
print(dependency, local, duplicate, member, first, second, unique);
"#
    );
    fs::write(&main, &source).unwrap();
    success(cli("check", &main));
    let expected = "2\n1\n3\n4\n5\n2 1 1 2 3 4 5\n";
    assert_eq!(success(cli("run", &main)), expected);
    let program =
        ModuleProgram::check_with_package_roots(&main, &source, &options, &packages).unwrap();
    let output = program
        .with_executable(|path| Command::new(path).output().map_err(|err| err.to_string()))
        .unwrap();
    assert_eq!(success(output), expected);

    let rejects = |entry: &Path, source: &str, file: &Path, code, span: &str| {
        let Err(error) =
            ModuleProgram::check_with_package_roots(entry, source, &options, &packages)
        else {
            panic!("expected resolution to fail in {}", entry.display());
        };
        let text = fs::read_to_string(file).unwrap();
        let start = text.find(span).unwrap();
        let end = start + span.len();
        let prefix = &text[..start];
        let line = 1 + prefix.bytes().filter(|b| *b == b'\n').count();
        let column = prefix.rsplit('\n').next().unwrap().len() + 1;
        assert_eq!(error.file, file);
        assert_eq!(error.code, code);
        assert_eq!((error.diagnostic.start, error.diagnostic.end), (start, end));
        assert_eq!(
            (error.diagnostic.line, error.diagnostic.column),
            (line, column)
        );
        assert_eq!(
            (error.end_line, error.end_column),
            (line, column + span.len())
        );
        for command in ["check", "run"] {
            let output = cli(command, entry);
            assert_eq!(output.status.code(), Some(1));
            assert!(output.stdout.is_empty());
            let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
            let diagnostic = &report["diagnostics"][0];
            assert_eq!(diagnostic["code"], code);
            assert_eq!(diagnostic["file"], file.to_str().unwrap());
            assert_eq!(diagnostic["message"], error.diagnostic.message);
            assert_eq!(
                diagnostic["range"],
                json!({
                    "start": {"line": line, "column": column},
                    "end": {"line": line, "column": column + span.len()},
                    "bytes": {"start": start, "end": end}
                })
            );
        }
        error.diagnostic.message
    };

    let reject_import = |request: &str, code| {
        let source = format!("// resolution fixture\nimport * as values from \"{request}\";\n");
        fs::write(&main, &source).unwrap();
        let message = rejects(&main, &source, &main, code, &format!("\"{request}\""));
        assert!(message.contains(&format!("'{request}'")), "{message}");
        message
    };
    let paths = |paths: &[&Path]| {
        paths
            .iter()
            .map(|path| format!("'{}'", path.display()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let local = app.join("shared.ky");
    let first_match = first.join("shared.ky");
    let second_match = second.join("shared.ky");
    assert_eq!(
        reject_import("shared.ky", "K4006"),
        format!(
            "ambiguous module 'shared.ky'; matches {}; use an explicit path with the full filename",
            paths(&[&local, &first_match, &second_match])
        )
    );
    assert_eq!(
        reject_import("absent.ky", "K4001"),
        format!(
            "cannot resolve module 'absent.ky'; tried {}",
            paths(&[
                &app.join("absent.ky"),
                &first.join("absent.ky"),
                &second.join("absent.ky")
            ])
        )
    );
    assert_eq!(
        reject_import("./fallback.ky", "K4001"),
        format!(
            "cannot resolve module './fallback.ky'; tried {}",
            paths(&[&app.join("./fallback.ky")])
        )
    );
    // A matching search-root subpath cannot rescue a missing declared package member.
    fs::create_dir(first.join("shared")).unwrap();
    module(&first.join("shared/missing.ky"), 6);
    assert_eq!(
        reject_import("shared/missing.ky", "K4001"),
        format!(
            "cannot resolve module 'shared/missing.ky' in package {}; tried {}",
            paths(&[&dependency]),
            paths(&[&dependency.join("missing.ky")])
        )
    );
    assert!(reject_import("shared/../first/shared.ky", "K4001")
        .ends_with(&paths(&[&dependency.join("../first/shared.ky")])));

    let inferred = app.join("shared.kyna");
    module(&inferred, 6);
    assert!(reject_import("./shared", "K4006").contains(&paths(&[&inferred, &local])));

    // Directory package diagnostics map to the member's own source.
    let directory = app.join("directory");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("a.ky"), "const other = 0;\n").unwrap();
    let member = directory.join("z.ky");
    fs::write(&member, "\nimport \"shared.ky\" as values;\n").unwrap();
    let message = rejects(&directory, "", &member, "K4006", "\"shared.ky\"");
    assert!(message.contains(&paths(&[&first_match, &second_match])));

    fs::create_dir(dependency.join("internal")).unwrap();
    module(&dependency.join("internal/hidden.ky"), 7);
    let source = "\nimport \"shared/internal/hidden.ky\" as hidden;\n";
    fs::write(&main, source).unwrap();
    assert!(
        rejects(&main, source, &main, "KSEM1042", "import").contains("shared/internal/hidden.ky")
    );

    let cycle = app.join("cycle.ky");
    fs::write(&cycle, "\nimport \"./main.ky\" as entry;\n").unwrap();
    let source = "\nimport \"./cycle.ky\" as cycle;\n";
    fs::write(&main, source).unwrap();
    assert_eq!(
        rejects(&main, source, &cycle, "K4002", "import"),
        format!(
            "module import cycle: {} -> {} -> {}",
            main.display(),
            cycle.display(),
            main.display()
        )
    );
}
