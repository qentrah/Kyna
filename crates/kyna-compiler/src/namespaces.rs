//! Standard namespaces shared by module resolution and expression checking.

/// Map each public member to its checked builtin function.
pub fn members(name: &str) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match name {
        "collections" => &[("sort", "sort"), ("unique", "unique")],
        "console" => &[("log", "log")],
        "crypto" => &[
            ("hmacSha256", "cryptoHmacSha256"),
            ("verifyHmacSha256", "cryptoVerifyHmacSha256"),
            ("sha256", "cryptoSha256"),
        ],
        "db" => &[
            ("query", "dbQuery"),
            ("execute", "dbQuery"),
            ("transaction", "dbTransaction"),
        ],
        "fs" => &[
            ("read", "readFile"),
            ("readAsync", "readFileAsync"),
            ("writeAsync", "writeFileAsync"),
            ("write", "writeFile"),
            ("exists", "fileExists"),
            ("remove", "removePath"),
            ("list", "listDirectory"),
            ("createDirectory", "createDirectory"),
            ("readJson", "readJsonFile"),
            ("writeJson", "writeJsonFile"),
        ],
        "gui" => &[
            ("window", "guiWindow"),
            ("row", "guiRow"),
            ("column", "guiColumn"),
            ("text", "guiText"),
            ("input", "guiInput"),
            ("checkbox", "guiCheckbox"),
            ("setChecked", "guiSetChecked"),
            ("panel", "guiPanel"),
            ("setText", "guiSetText"),
            ("read", "guiRead"),
            ("button", "guiButton"),
            ("after", "guiAfter"),
            ("run", "guiRun"),
            ("quit", "guiQuit"),
            ("icon", "guiIcon"),
            ("onLifecycle", "guiOnLifecycle"),
            ("unsubscribe", "guiUnsubscribe"),
            ("draw", "guiDraw"),
        ],
        "http" => &[
            ("server", "httpServer"),
            ("response", "httpResponse"),
            ("json", "httpJson"),
            ("redirect", "httpRedirect"),
            ("fetch", "fetch"),
            ("fetchAsync", "fetchAsync"),
            ("tryFetch", "fetchResult"),
        ],
        "json" => &[("parse", "jsonParse"), ("stringify", "jsonStringify")],
        "math" => &[("sqrt", "mathSqrt"), ("intDiv", "intDiv")],
        "os" => &[
            ("name", "osName"),
            ("cwd", "osWorkingDirectory"),
            ("architecture", "osArchitecture"),
        ],
        "process" => &[
            ("env", "processEnv"),
            ("json", "jsonParse"),
            ("stringify", "jsonStringify"),
            ("run", "processRun"),
        ],
        "slog" => &[
            ("info", "slogInfo"),
            ("warn", "slogWarn"),
            ("error", "slogError"),
        ],
        "terminal" => &[
            ("interactive", "terminalIsInteractive"),
            ("supportsColor", "terminalSupportsColor"),
        ],
        "toml" => &[("parse", "tomlParse"), ("stringify", "tomlStringify")],
        "xml" => &[("parse", "xmlParse"), ("stringify", "xmlStringify")],
        _ => return None,
    })
}

pub(crate) fn resolve(name: &str, member: &str) -> Option<&'static str> {
    members(name)?
        .iter()
        .find_map(|&(key, value)| (key == member).then_some(value))
}
