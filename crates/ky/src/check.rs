use kyna_sdk::modules::ModuleReport;
use serde_json::json;
use std::path::Path;

pub fn project_error(
    file: &std::path::Path,
    code: &'static str,
    message: &str,
    json_output: bool,
) -> String {
    render(
        &ModuleReport {
            file: file.to_owned(),
            code,
            end_line: 1,
            end_column: 1,
            diagnostic: Box::new(
                kyna_sdk::Diagnostic {
                    code,
                    message: message.to_owned(),
                    start: 0,
                    end: 0,
                    line: 1,
                    column: 1,
                }
                .into(),
            ),
        },
        json_output,
    )
}

pub fn usage(file: &Path, message: &str, json_output: bool) -> String {
    project_error(file, "KCLI1002", message, json_output)
}

pub fn render(error: &ModuleReport, json_output: bool) -> String {
    if !json_output {
        return error.to_string();
    }
    let d = &error.diagnostic;
    let labels: Vec<_> = d.binding_origin.iter().map(|origin| {
        json!({
            "message": "binding initialized here",
            "file": origin.file,
            "range": {
                "start": {"line": origin.line, "column": origin.column},
                "end": {"line": origin.line, "column": origin.column + origin.end - origin.start},
                "bytes": {"start": origin.start, "end": origin.end}
            }
        })
    }).collect();
    json!({
        "schema": "kyna.diagnostic/v1", "version": 1,
        "diagnostics": [{"code": error.code, "category": if error.code=="KCLI1002" {"usage"} else if error.code.starts_with("KBUILD") {"build"} else {"language"}, "severity": "error",
            "message": d.message, "file": error.file.to_string_lossy(), "range": {
                "start": {"line":d.line,"column":d.column}, "end": {"line":error.end_line,"column":error.end_column}, "bytes": {"start": d.start, "end": d.end}
            }, "labels": labels, "notes": [], "help": "", "causes": [], "callFrames": []
        }]
    }).to_string()
}

pub fn print_types(file: &Path, program: &kyna_sdk::modules::ModuleProgram) {
    let absolute = kyna_sdk::modules::canonical(file);
    let identifiers: Vec<_> = program.identifier_types().iter().filter_map(|info| {
        let at = &info.location;
        let declaration = &info.declaration;
        if Path::new(&at.file) != file && Path::new(&at.file) != absolute {
            return None;
        }
        Some(json!({
            "start": at.start, "end": at.end, "type": info.type_name, "kind": info.kind,
            "declaration": {
                "file": declaration.file, "line": declaration.line, "column": declaration.column,
                "start": declaration.start, "end": declaration.end
            }
        }))
    }).collect();
    println!(
        "{}",
        json!({"schema":"kyna.types/v1", "identifiers":identifiers})
    );
}
