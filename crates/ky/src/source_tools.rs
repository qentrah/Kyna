//! Inspection and formatting commands for Kyna source files.
mod format;
use serde_json::json;
use std::{
    ffi::OsString,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub(crate) fn dispatch(args: &[OsString]) -> Option<Result<(), String>> {
    let command = args.first()?.to_str()?;
    match command {
        "inspect" | "tokens" | "ast" | "hir" | "mir" => Some(inspect(command, &args[1..])),
        "fmt" => Some(format::run(&args[1..])),
        _ => None,
    }
}

fn bytes(path: &Path) -> Result<Vec<u8>, String> {
    if path == Path::new("-") {
        let mut data = Vec::new();
        io::stdin()
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        Ok(data)
    } else {
        fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

fn inspect(command: &str, args: &[OsString]) -> Result<(), String> {
    let mut file = None;
    let mut json_output = false;
    let mut paths = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--json" | "--format=json") => json_output = true,
            Some("--format") => match iter.next().and_then(|s| s.to_str()) {
                Some("json") => json_output = true,
                Some("text") => json_output = false,
                _ => return Err("expected json or text after --format".into()),
            },
            Some("--module-path") => paths.push(PathBuf::from(
                iter.next().ok_or("--module-path requires a path")?,
            )),
            Some("--no-color" | "--no-interactive") => {}
            _ if file.is_none() => file = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument {}", arg.to_string_lossy())),
        }
    }
    let path = file.ok_or_else(|| format!("{command} requires a filename or '-'"))?;
    let data = bytes(&path)?;
    if command == "inspect" {
        return inspect_bytes(&data, json_output);
    }
    let src = std::str::from_utf8(&data).map_err(|e| e.to_string())?;
    if matches!(command, "ast" | "hir" | "mir") {
        let options = kyna_sdk::modules::ModuleOptions {
            paths,
            ..Default::default()
        };
        let packages = crate::dependencies::packages(&path)?;
        let program = kyna_sdk::modules::ModuleProgram::check_with_package_roots(
            &path, src, &options, &packages,
        )
        .map_err(|e| e.to_string())?;
        if command == "ast" {
            let declarations = program.declarations();
            if json_output {
                let list: Vec<_> = declarations.iter().map(|d|json!({"kind":d.kind,"name":d.name,"exported":d.exported,"range":{"start":{"line":d.line,"column":d.column},"end":{"line":d.end_line,"column":d.end_column}}})).collect();
                println!("{}", json!({"version":1,"module":path,"declarations":list}));
            } else {
                for d in declarations {
                    print!("({}{}", if d.exported { "export " } else { "" }, d.kind);
                    if !d.name.is_empty() {
                        print!(" {}", d.name);
                    }
                    println!(" @{}:{})", d.line, d.column);
                }
            }
        } else {
            let listing = if command == "hir" {
                program.hir()
            } else {
                program.mir()?
            };
            if json_output {
                println!("{}", json!({"version":1,"module":path,(command):listing}));
            } else {
                print!("{listing}");
            }
        }
        return Ok(());
    }
    let tokens = kyna_sdk::tokenize(src);
    if json_output {
        let list: Vec<_> = tokens
            .iter()
            .map(|t| json!({"kind":t.kind,"lexeme":t.text,"line":t.line,"column":t.column}))
            .collect();
        println!("{}", json!({"version":1,"tokens":list}));
    } else {
        for t in &tokens {
            println!("{}:{} {}  {}", t.line, t.column, t.kind, t.text);
        }
    }
    let errors: Vec<_> = tokens
        .iter()
        .filter_map(|t| {
            t.error.map(|(code, msg)| {
                format!(
                    "{}:{}:{}: error[{code}]: {msg}",
                    path.display(),
                    t.line,
                    t.column
                )
            })
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn inspect_bytes(b: &[u8], json_output: bool) -> Result<(), String> {
    let bom = b.starts_with(&[0xef, 0xbb, 0xbf]);
    let nul = b.iter().filter(|&&c| c == 0).count();
    let crlf = b.windows(2).filter(|x| *x == b"\r\n").count();
    let trailing = b.ends_with(b"\n");
    let lines = b.iter().filter(|&&c| c == b'\n').count() + usize::from(!b.is_empty() && !trailing);
    let suspicious = bom || nul != 0;
    if json_output {
        println!(
            "{}",
            json!({"schema":"kyna.source-inspection/v1","bytes":b.len(),"lines":lines,"utf8Bom":bom,"nulBytes":nul,"crlf":crlf,"trailingNewline":trailing,"suspicious":suspicious})
        );
    } else {
        println!("Kyna source inspection\n  bytes: {}\n  lines: {lines}\n  UTF-8 BOM: {}\n  NUL bytes: {nul}\n  CRLF endings: {crlf}\n  trailing newline: {}\n  status: {}",b.len(),if bom{"present"}else{"none"},if trailing{"yes"}else{"no"},if suspicious{"suspicious bytes found"}else{"clean"});
    }
    if suspicious {
        Err(String::new())
    } else {
        Ok(())
    }
}
