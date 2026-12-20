use std::ffi::OsString;

/// Move a known subcommand before leading global options without inspecting their values.
pub(super) fn normalize(args: &mut [OsString]) {
    let mut i = 0;
    while let Some(arg) = args.get(i).and_then(|s| s.to_str()) {
        match arg {
            "--no-color"
            | "--no-interactive"
            | "--quiet"
            | "--json"
            | "--diagnostic-format=json" => i += 1,
            "--metrics-file"
            | "--color"
            | "--module-path"
            | "--source-overlay"
            | "--source-name"
            | "--diagnostic-format" => i += 2,
            "check" | "build" | "run" | "serve" | "dev" | "tokens" | "inspect" | "fmt" | "self"
            | "doctor" | "generate" | "ast" | "hir" | "mir" | "create" | "new" | "init" | "add"
            | "remove" | "install" | "repl"
                if i > 0 =>
            {
                args[..=i].rotate_right(1);
                break;
            }
            _ => break,
        }
    }
}
