use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn ky(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(root)
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args(args)
        .output()
        .unwrap()
}
fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn git(root: &Path, args: &[&str]) -> String {
    successful(
        Command::new("git")
            .current_dir(root)
            .env("GIT_ALLOW_PROTOCOL", "file")
            .args(args)
            .output()
            .unwrap(),
    )
}

fn commit_all(root: &Path) -> String {
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Kyna Tests",
            "-c",
            "user.email=tests@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "-qm",
            "Package fixture",
        ],
    );
    git(root, &["rev-parse", "HEAD"]).trim().into()
}

fn package_error(root: &Path, code: &str, message: &str) {
    let failed = ky(root, &["check", "--json"]);
    assert_eq!(
        failed.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&failed.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&failed.stderr)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&failed.stderr)));
    let diagnostic = &data["diagnostics"][0];
    assert_eq!(diagnostic["code"], code);
    let actual = diagnostic["message"].as_str().unwrap();
    if code == "K4004" {
        assert_eq!(actual, message);
    } else {
        assert!(actual.starts_with(message), "{actual}");
    }
    assert!(diagnostic["file"].as_str().unwrap().ends_with("main.ky"));
    assert_eq!(diagnostic["range"]["start"]["line"], 1);
    let column = if code == "K4004" { 1 } else { 24 };
    assert_eq!(diagnostic["range"]["start"]["column"], column);
}

#[test]
fn declared_package_imports_work_from_path_and_pinned_git() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let library = root.join("library-checkout");
    fs::create_dir_all(library.join("src")).unwrap();
    fs::write(
        library.join("kyna.toml"),
        "[project]\nname = 'upstream-library'\nentry = 'src/public.ky'\n",
    )
    .unwrap();
    let entry = library.join("src/public.ky");
    let exports = "import { base } from \"./helper.ky\";\nexport fn answer(): int { return base() + 2; }\nfn hidden(): int { return 1; }\n";
    fs::write(&entry, exports).unwrap();
    fs::write(
        library.join("src/helper.ky"),
        "export fn base(): int { return 40; }\n",
    )
    .unwrap();
    git(&library, &["init", "-q"]);
    let pinned = commit_all(&library);
    fs::write(&entry, "export fn answer(): int { return 0; }\n").unwrap();
    commit_all(&library);
    // Path imports use the live files. Git imports use the commit even after HEAD moves.
    fs::write(&entry, exports).unwrap();

    let main = "import { answer } from \"shared\";\nprint(answer());\n";
    for (kind, add) in [
        (
            "path",
            vec!["add", "shared", "--path", "../library-checkout"],
        ),
        (
            "git",
            vec![
                "add",
                "shared",
                "--git",
                "../library-checkout",
                "--rev",
                &pinned,
            ],
        ),
    ] {
        let app = root.join(kind);
        fs::create_dir(&app).unwrap();
        fs::write(app.join(".gitignore"), "/.kyna/\n").unwrap();
        fs::write(app.join("kyna.toml"), "[project]\nentry = 'main.ky'\n").unwrap();
        fs::write(app.join("main.ky"), main).unwrap();
        package_error(
            &app,
            "K4001",
            "package 'shared' is not declared in [dependencies]",
        );
        successful(ky(&app, &add));
        let lock = fs::read(app.join("kyna.lock")).unwrap();
        let table: toml::Table = std::str::from_utf8(&lock).unwrap().parse().unwrap();
        let package = &table["package"].as_array().unwrap()[0];
        assert_eq!(table["version"].as_integer(), Some(1));
        assert_eq!(package["name"].as_str(), Some("shared"));
        if kind == "git" {
            assert_eq!(package["source"].as_str(), Some("git+../library-checkout"));
            assert_eq!(package["revision"].as_str(), Some(pinned.as_str()));
            fs::remove_file(app.join("kyna.lock")).unwrap();
            package_error(
                &app,
                "K4005",
                "package 'shared' is not installed; run 'ky install'",
            );
            fs::write(app.join("kyna.lock"), &lock).unwrap();
            fs::remove_dir_all(app.join(".kyna/git/shared").join(&pinned)).unwrap();
            successful(ky(&app, &["install", "--locked"]));
        } else {
            assert_eq!(package["checksum"].as_str(), Some("local"));
            let moved = root.join("temporarily-moved");
            fs::rename(&library, &moved).unwrap();
            package_error(
                &app,
                "K4005",
                "package 'shared' is not installed; run 'ky install'",
            );
            fs::rename(moved, &library).unwrap();
        }
        assert_eq!(successful(ky(&app, &["run"])), "42\n");

        git(&app, &["init", "-q"]);
        commit_all(&app);
        let restored = format!("{kind}-restored");
        git(
            root,
            &["-c", "core.autocrlf=true", "clone", "-q", kind, &restored],
        );
        let restored = root.join(restored);
        assert!(!restored.join(".kyna").exists());
        if kind == "git" {
            package_error(
                &restored,
                "K4005",
                "package 'shared' is not installed; run 'ky install'",
            );
        }
        // Git on Windows can check out the lockfile with CRLF line endings.
        let checked_out_lock = fs::read(restored.join("kyna.lock")).unwrap();
        assert_eq!(
            checked_out_lock,
            std::str::from_utf8(&lock)
                .unwrap()
                .replace('\n', "\r\n")
                .into_bytes()
        );
        successful(ky(&restored, &["install", "--locked"]));
        assert_eq!(
            fs::read(restored.join("kyna.lock")).unwrap(),
            checked_out_lock
        );
        // A declared package takes precedence over an implicit lookup of a local file.
        fs::write(
            restored.join("shared.ky"),
            "export fn answer(): int { return -1; }\n",
        )
        .unwrap();
        successful(ky(&restored, &["check"]));
        assert_eq!(successful(ky(&restored, &["run"])), "42\n");
        fs::write(
            restored.join("main.ky"),
            "import { hidden } from \"shared\";\n",
        )
        .unwrap();
        package_error(&restored, "K4004", "module does not export 'hidden'");
        fs::write(
            restored.join("main.ky"),
            "import { answer } from \"./shared.ky\";\nprint(answer());\n",
        )
        .unwrap();
        assert_eq!(successful(ky(&restored, &["run"])), "-1\n");
    }
}

#[test]
fn directory_namespaces_declarations_and_source_locations() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let lib = root.join("lib");
    fs::create_dir(&lib).unwrap();
    fs::write(
        lib.join("types.kyna.d"),
        "export type Count = int; print(\"ambient initializer\");",
    )
    .unwrap();
    fs::write(
        lib.join("a.ky"),
        "export default fn value(): Count {return 42;}",
    )
    .unwrap();
    fs::write(lib.join("b.kyna"),"import { value as local } from \"./a.ky\"; export fn twice(): int {return local()+value();} print(twice());").unwrap();
    fs::write(lib.join("b_test.kyna"), "invalid !!!").unwrap();
    assert_eq!(successful(ky(root, &["run", "lib"])), "84\n");
    fs::write(
        root.join("main.ky"),
        "import first, {twice} from \"./lib\"; print(first(),twice());",
    )
    .unwrap();
    assert_eq!(successful(ky(root, &["run", "main.ky"])), "84\n42 84\n");
    assert!(successful(ky(root, &["run", "lib/types.kyna.d"])).is_empty());
    fs::write(lib.join("c.ky"), "\nvar text: str = 42;").unwrap();
    let failed = ky(root, &["check", "main.ky", "--json"]);
    assert!(!failed.status.success());
    let data: serde_json::Value = serde_json::from_slice(&failed.stderr).unwrap();
    assert_eq!(
        Path::new(data["diagnostics"][0]["file"].as_str().unwrap())
            .file_name()
            .unwrap(),
        "c.ky"
    );
    assert_eq!(data["diagnostics"][0]["range"]["start"]["line"], 2);
}

#[test]
fn native_bundle_stages_declared_assets_and_rejects_escape() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    fs::create_dir_all(root.join("assets")).unwrap();
    fs::write(
        root.join("main.kyna"),
        "print(readFile(\"assets/info.txt\"));",
    )
    .unwrap();
    fs::write(root.join("assets/info.txt"), "payload").unwrap();
    let manifest = |asset: &str| {
        format!("[project]\nname='demo'\nentry='main.kyna'\n[build]\nassets=['{asset}']\n")
    };
    fs::write(root.join("kyna.toml"), manifest("assets/info.txt")).unwrap();
    successful(ky(&root, &["build", "--bundle", "../output"]));
    let bundle = temp.path().join("output");
    assert!(bundle
        .join(format!("bin/application{}", std::env::consts::EXE_SUFFIX))
        .is_file());
    assert!(bundle.join("SHA256SUMS").is_file());
    assert!(!bundle.join("bin/ky").exists());
    let result = if cfg!(windows) {
        Command::new("cmd")
            .args(["/c"])
            .arg(bundle.join("run.cmd"))
            .output()
            .unwrap()
    } else {
        Command::new(bundle.join("run")).output().unwrap()
    };
    assert_eq!(successful(result), "payload\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink(bundle.join("SHA256SUMS"), root.join("external")).unwrap();
    let invalid = [
        "../outside",
        "missing",
        #[cfg(unix)]
        "external",
    ];
    for asset in invalid {
        fs::write(root.join("kyna.toml"), manifest(asset)).unwrap();
        let rejected = ky(&root, &["build", "--bundle", "../bad", "--json"]);
        assert_eq!(rejected.status.code(), Some(2));
        let data: serde_json::Value = serde_json::from_slice(&rejected.stderr).unwrap();
        assert_eq!(data["diagnostics"][0]["code"], "KBUILD1002");
        assert!(!temp.path().join("bad").exists());
    }
}
