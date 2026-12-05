use kyna_sdk::modules::{ModuleOptions, ModuleProgram};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Output, Stdio},
    thread,
    time::Duration,
};

fn ky(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(root)
        .env("KYNA_EXPORT_CACHE_DIR", root.join("export-cache"))
        .env_remove("KYNA_DISABLE_EXPORT_CACHE")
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

#[test]
fn bundled_libraries_run_alongside_file_and_package_imports() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dependency = root.join("dependency");
    fs::create_dir(&dependency).unwrap();
    fs::write(root.join("kyna.toml"), "[project]\nentry = 'main.ky'\n").unwrap();
    fs::write(
        dependency.join("kyna.toml"),
        "[project]\nentry = 'public.ky'\n",
    )
    .unwrap();
    fs::write(
        dependency.join("public.ky"),
        r#"use std::math as lib;
export fn value(): float { return lib.sqrt(16.0); }"#,
    )
    .unwrap();
    fs::write(
        root.join("http.ky"),
        r#"export type Count = int;
export fn value(): Count { return 2; }"#,
    )
    .unwrap();
    fs::write(
        root.join("facade.ky"),
        r#"import type { Count } from "./http.ky";
import { value } from "./http.ky";
export type { Count };
export { value };"#,
    )
    .unwrap();

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    let response = thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = server.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut headers = BufReader::new(&stream);
            loop {
                let mut line = String::new();
                if headers.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\n")
                .unwrap();
            stream.write_all(b"hello").unwrap();
        }
    });
    let source = format!(
        r#"use std::io;
use std::http as lib;
import "./http.ky" as http;
import * as dependency from "http";
import type {{ Count }} from "./facade.ky";
import {{ value }} from "./facade.ky";
fn httpGet(url: str): str {{ return "local"; }}
fn shadow(io: Count): Count {{ return io + 1; }}
io.write("message.txt", "hello");
print(io.copy("message.txt", "copy.txt"), io.read("copy.txt"), fs.read("message.txt"));
print(http.value(), dependency.value(), value(), shadow(2));
print(lib.get("{url}"), httpGet("{url}"));
print(lib.request("mock://kyna/users").value.status);
"#
    );
    let entry = root.join("main.ky");
    fs::write(&entry, &source).unwrap();
    successful(ky(root, &["add", "http", "--path", "./dependency"]));
    successful(ky(root, &["check"]));
    let expected = "5 hello hello\n2 4 2 3\nhello local\n200\n";
    assert_eq!(successful(ky(root, &["run"])), expected);

    let options = ModuleOptions {
        packages: [("http".into(), dependency)].into(),
        ..Default::default()
    };
    let program = ModuleProgram::check(&entry, &source, &options).unwrap();
    assert!(program
        .declarations()
        .iter()
        .any(|d| d.kind == "import" && d.name == "lib"));
    let output = program
        .with_executable(|path| {
            Command::new(path)
                .current_dir(root)
                .output()
                .map_err(|e| e.to_string())
        })
        .unwrap();
    assert_eq!(successful(output), expected);
    response.join().unwrap();
}

#[test]
fn bundled_import_diagnostics_and_directory_file_scopes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dir = root.join("lib");
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("a.ky"),
        "use std::http as lib; export fn header(): object { return lib.response(\"ok\"); }",
    )
    .unwrap();
    fs::write(
        dir.join("b.ky"),
        "use std::math as lib; export fn score(): float { return lib.sqrt(9.0); }",
    )
    .unwrap();
    fs::write(
        root.join("main.ky"),
        "import \"./lib\" as pkg; print(pkg.score());",
    )
    .unwrap();
    // Exercise both cold and warm dependency resolution.
    successful(ky(root, &["check", "main.ky"]));
    successful(ky(root, &["check", "main.ky"]));
    assert!(root
        .join("export-cache")
        .read_dir()
        .unwrap()
        .next()
        .is_some());

    let broken = "export fn leak(): float { return lib.sqrt(9.0); }";
    fs::write(dir.join("c.ky"), broken).unwrap();
    let output = ky(root, &["check", "main.ky", "--json"]);
    assert!(!output.status.success());
    let data: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    let diagnostic = &data["diagnostics"][0];
    assert_eq!(diagnostic["code"], "KSEM2404");
    assert!(diagnostic["file"].as_str().unwrap().ends_with("c.ky"));

    for (source, code, marked) in [
        ("use std::missing;", "K4004", "missing"),
        ("use std::io; io.missing();", "KSEM2404", "missing"),
        ("use std::math as http; http.json(0);", "KSEM2404", "json"),
        ("http.request(\"http://localhost\");", "KSEM2404", "request"),
        ("use std::http; http.request();", "KSEM1204", "request"),
        ("use std::http; http.request(42);", "KSEM1205", "request"),
        ("use std::io; use std::math as io;", "K4003", "io"),
        ("use std::io; io.read = 0;", "K4003", "read"),
        ("use std::io; const io = 0;", "K4003", "io"),
    ] {
        let error = kyna_sdk::check_detailed(source).unwrap_err();
        assert_eq!(error.code, code, "{source}");
        assert_eq!(error.start, source.rfind(marked).unwrap(), "{source}");
        assert_eq!(&source[error.start..error.end], marked, "{source}");
    }
    let file = root.join("main.ky");
    let conflict = "use std::io as pkg; import \"./lib/a.ky\" as pkg;";
    let error = ModuleProgram::check(&file, conflict, &Default::default())
        .err()
        .unwrap();
    assert_eq!(error.code, "K4003");
    assert_eq!(error.diagnostic.start, conflict.find("pkg").unwrap());

    fs::write(&file, "use   std :: io  as files;\n").unwrap();
    successful(ky(root, &["fmt", "main.ky"]));
    assert_eq!(fs::read_to_string(file).unwrap(), "use std::io as files;\n");
}

#[test]
fn bundled_aliases_persist_in_repl_submissions() {
    let temp = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ky"))
        .current_dir(temp.path())
        .args(["repl", "--no-interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(
        input,
        r#"use std::io as files
files.write("data.txt", "interactive");
use std::http;
fn httpJson(value: any, status: int): int {{ return 999; }}
print(files.read("data.txt"), http.json({{ ok: true }}, 201).status);
:quit"#
    )
    .unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(successful(output).contains("interactive 201"));
}
