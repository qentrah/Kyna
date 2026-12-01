use kyna_sdk::modules::ModuleError;
use serde_json::json;
use std::path::Path;

pub fn usage(file: &Path, message: &str, json_output: bool) -> String {
    render(
        &ModuleError {
            file: file.to_owned(),
            code: "KCLI1002",
            end_line: 1,
            end_column: 1,
            diagnostic: kyna_sdk::Diagnostic {
                code: "KCLI1002",
                message: message.to_owned(),
                start: 0,
                end: 0,
                line: 1,
                column: 1,
            },
        },
        json_output,
    )
}

pub fn render(error: &ModuleError, json_output: bool) -> String {
    if !json_output {
        return error.to_string();
    }
    let d = &error.diagnostic;
    json!({
        "schema": "kyna.diagnostic/v1", "version": 1,
        "diagnostics": [{"code": error.code, "category": if error.code=="KCLI1002" {"usage"} else {"language"}, "severity": "error",
            "message": d.message, "file": error.file.to_string_lossy(), "range": {
                "start": {"line":d.line,"column":d.column}, "end": {"line":error.end_line,"column":error.end_column}, "bytes": {"start": d.start, "end": d.end}
            }, "labels": [], "notes": [], "help": "", "causes": [], "callFrames": []
        }]
    }).to_string()
}
