#[path = "extra_builtins.rs"]
mod extra_builtins;
#[path = "scientific_builtins.rs"]
mod scientific_builtins;
#[path = "service_builtins.rs"]
mod service_builtins;
use super::expressions::Value;
use super::lexer::Token;
use super::{Diagnostic, Expr, Type};

pub(super) fn uses_argument_spans(name: &str) -> bool {
    name.starts_with("math") || matches!(name, "textFromCodePoint" | "textCodePointAt")
}

/// The runtime name is always selected from this compiler-owned catalog.
#[derive(Debug, Clone, Copy)]
pub struct Builtin {
    pub runtime: &'static str,
    pub result: Type,
}
impl Builtin {
    pub fn gui(self) -> bool {
        self.runtime.starts_with("gui_")
    }
    pub fn needs_session(self) -> bool {
        matches!(
            self.runtime,
            "delay"
                | "service_fetch_async"
                | "service_fetch_url_async"
                | "read_file_async"
                | "write_file_async"
                | "yield_task"
                | "schedule"
                | "cancel"
                | "run_tasks"
                | "run_next"
                | "gui_button"
                | "gui_checkbox"
                | "gui_after"
                | "gui_on_lifecycle"
                | "apply"
                | "array_map"
                | "array_filter"
                | "array_reduce"
                | "array_find"
                | "array_any"
                | "array_all"
                | "sort_with"
                | "measure"
        )
    }
}

pub(super) fn array_method(member: &str) -> Option<&'static str> {
    Some(match member {
        "map" => "map",
        "filter" => "filter",
        "reduce" => "reduce",
        "find" => "find",
        "some" => "any",
        "every" => "all",
        "push" => "@array.push",
        "pop" => "pop",
        "size" | "length" | "len" => "len",
        "first" => "peekQueue",
        "last" => "@array.last",
        "get" => "@array.get",
        "setAt" => "@array.set",
        "contains" | "includes" => "@array.contains",
        "indexOf" => "@array.index",
        "clear" => "@array.clear",
        "reverse" => "@array.reverse",
        "join" => "@array.join",
        "slice" => "@array.slice",
        "isEmpty" => "queueIsEmpty",
        "concat" => "@array.concat",
        _ => return None,
    })
}

pub(crate) fn bundled_namespace(namespace: &str) -> bool {
    matches!(
        namespace,
        "io" | "fs"
            | "http"
            | "collections"
            | "console"
            | "crypto"
            | "db"
            | "gui"
            | "json"
            | "math"
            | "os"
            | "process"
            | "slog"
            | "text"
            | "terminal"
            | "toml"
            | "xml"
    )
}

pub(super) fn bundled_member(namespace: &str, member: &str) -> Option<&'static str> {
    match (namespace, member) {
        ("io", "copy") => Some("copyFile"),
        ("io", _) => namespace_builtin("fs", member),
        ("http", "get") => Some("httpGet"),
        ("http", "request") => Some("http.request"),
        _ => namespace_builtin(namespace, member),
    }
}

pub(super) fn namespace_builtin(namespace: &str, member: &str) -> Option<&'static str> {
    Some(match (namespace, member) {
        ("math", "intDiv") => "intDiv",
        ("math", "atan2") => "mathAtan2",
        ("math", "exp") => "mathExp",
        ("math", "acos") => "mathAcos",
        ("math", "floor") => "mathFloor",
        ("math", "abs") => "mathAbs",
        ("math", "max") => "mathMax",
        ("math", "sin") => "mathSin",
        ("math", "cos") => "mathCos",
        ("math", "clamp") => "mathClamp",
        ("math", "sqrt") => "mathSqrt",
        ("os", "name") => "osName",
        ("os", "cwd") => "osWorkingDirectory",
        ("os", "architecture") => "osArchitecture",
        ("text", "codePointAt") => "textCodePointAt",
        ("text", "fromCodePoint") => "textFromCodePoint",
        ("terminal", "interactive") => "terminalIsInteractive",
        ("terminal", "supportsColor") => "terminalSupportsColor",
        ("fs", "readAsync") => "readFileAsync",
        ("fs", "writeAsync") => "writeFileAsync",
        ("http", "fetchAsync") => "fetchAsync",
        ("fs", "read") => "readFile",
        ("fs", "write") => "writeFile",
        ("fs", "exists") => "fileExists",
        ("fs", "remove") => "removePath",
        ("fs", "list") => "listDirectory",
        ("fs", "createDirectory") => "createDirectory",
        ("process", "env") => "processEnv",
        ("console", "log") => "log",
        ("gui", "window") => "guiWindow",
        ("gui", "row") => "guiRow",
        ("gui", "column") => "guiColumn",
        ("gui", "text") => "guiText",
        ("gui", "input") => "guiInput",
        ("gui", "checkbox") => "guiCheckbox",
        ("gui", "setChecked") => "guiSetChecked",
        ("gui", "panel") => "guiPanel",
        ("gui", "setText") => "guiSetText",
        ("gui", "read") => "guiRead",
        ("gui", "button") => "guiButton",
        ("gui", "after") => "guiAfter",
        ("gui", "run") => "guiRun",
        ("gui", "quit") => "guiQuit",
        ("gui", "icon") => "guiIcon",
        ("gui", "onLifecycle") => "guiOnLifecycle",
        ("gui", "unsubscribe") => "guiUnsubscribe",
        ("gui", "draw") => "guiDraw",
        ("collections", "sort") => "sort",
        ("collections", "unique") => "unique",
        _ => {
            return service_builtins::namespace(namespace, member)
                .or_else(|| extra_builtins::namespace(namespace, member))
        }
    })
}

pub(super) fn math_overload(name: &str) -> Option<(&'static str, usize, &'static str)> {
    match name {
        "mathAbs" => Some(("abs", 1, "@math.absInt")),
        "mathMax" => Some(("max", 2, "@math.maxInt")),
        "mathClamp" => Some(("clamp", 3, "@math.clampInt")),
        _ => None,
    }
}

pub(super) fn call<'s>(
    name: Token<'s>,
    args: Vec<Value>,
    at: Token<'s>,
    token_at: impl Fn(usize) -> Token<'s>,
) -> Result<Value, Diagnostic> {
    use Type::{Array, Int, Void};
    if name.text == "argInt" {
        let [arg]: [Value; 1] = args
            .try_into()
            .map_err(|_| at.error("argInt expects one argument"))?;
        return Ok(Value::new(
            Expr::ArgInt(Box::new(arg.require(Int, at)?)),
            Int,
        ));
    }
    if name.text == "@array.concat" {
        let values = args.into_iter().map(Value::boxed).collect();
        return Ok(Value::new(
            Expr::Builtin(
                Builtin {
                    runtime: "array_concat",
                    result: Array,
                },
                values,
            ),
            Array,
        ));
    }
    if matches!(name.text, "log" | "print") {
        let values = args.into_iter().map(Value::boxed).collect();
        return Ok(Value::new(
            Expr::Builtin(
                Builtin {
                    runtime: "log",
                    result: Void,
                },
                values,
            ),
            Void,
        ));
    }
    // Select the overload before unboxing dynamic operands. Keep integer
    // inputs in i64 so values above 2^53 are never rounded through f64.
    let mut key = name.text;
    if let Some((label, _, integer)) =
        math_overload(key).filter(|(_, arity, _)| *arity == args.len())
    {
        match args.iter().find(|v| v.ty != Type::Any).map(|v| v.ty) {
            Some(Int) => key = integer,
            None => {
                return Err(at.coded(
                    "KSEM1205",
                    format!("{label} needs an int or float argument to determine its type"),
                ))
            }
            _ => {}
        }
    }
    let (runtime, params, result) = signature(key, args.len())
        .ok_or_else(|| at.error(format!("unknown function '{}'", name.text)))?;
    if params.len() != args.len() {
        return Err(at.coded(
            "KSEM1204",
            format!("incorrect argument count for '{}'", at.text),
        ));
    }
    let operands = args
        .into_iter()
        .zip(params)
        .map(|(a, t)| {
            let site = if uses_argument_spans(name.text) && !a.tokens.is_empty() {
                token_at(a.tokens.start)
            } else {
                at
            };
            a.require(*t, site).map_err(|e| e.with_code("KSEM1205"))
        })
        .collect::<Result<_, _>>()?;
    Ok(Value::new(
        Expr::Builtin(Builtin { runtime, result }, operands),
        result,
    ))
}

pub(super) fn signature(name: &str, arity: usize) -> Option<(&'static str, &'static [Type], Type)> {
    use Type::{Any, Array, Bool, Float, Int, Object, Text, Void};
    Some(match name {
        "yieldTask" => ("yield_task", &[], Void),
        "runNext" => ("run_next", &[], Bool),
        "runTasks" => ("run_tasks", &[], Void),
        "utf8Encode" => ("utf8_encode", &[Text], Type::Bytes),
        "utf8Decode" => ("utf8_decode", &[Type::Bytes], Text),
        "bytesFromArray" => ("bytes_from_array", &[Array], Type::Bytes),
        "bytesToArray" => ("bytes_to_array", &[Type::Bytes], Array),
        "u64" => ("to_u64", &[Any], Type::U64),
        "f32" => ("to_f32", &[Any], Type::F32),
        "i64" => ("to_i64", &[Any], Int),
        "f64" => ("to_f64", &[Any], Float),
        "@array.push" => ("array_push", &[Array, Any], Array),
        "@array.last" => ("array_last", &[Array], Any),
        "@array.get" => ("array_get", &[Array, Int], Any),
        "@array.set" => ("array_set", &[Array, Int, Any], Array),
        "@array.contains" => ("array_contains", &[Array, Any], Bool),
        "@array.index" => ("array_index", &[Array, Any], Int),
        "@array.clear" => ("array_clear", &[Array], Array),
        "@array.reverse" => ("array_reverse", &[Array], Array),
        "@array.join" if arity == 1 => ("array_join_plain", &[Array], Text),
        "@array.join" => ("array_join", &[Array, Text], Text),
        "@array.slice" if arity == 1 => ("array_copy", &[Array], Array),
        "@array.slice" if arity == 2 => ("array_tail", &[Array, Int], Array),
        "@array.slice" => ("array_slice", &[Array, Int, Int], Array),
        "len" => ("value_len", &[Any], Int),
        "typeOf" => ("type_of", &[Any], Text),
        "intDiv" => ("int_div", &[Int, Int], Int),
        "mathAtan2" => ("float_atan2", &[Float, Float], Float),
        "mathExp" => ("float_exp", &[Float], Float),
        "mathAcos" => ("float_acos", &[Float], Float),
        "mathFloor" => ("float_floor", &[Float], Float),
        "mathAbs" => ("float_abs", &[Float], Float),
        "@math.absInt" => ("int_abs", &[Int], Int),
        "mathMax" => ("float_max", &[Float, Float], Float),
        "@math.maxInt" => ("int_max", &[Int, Int], Int),
        "mathSin" => ("float_sin", &[Float], Float),
        "mathCos" => ("float_cos", &[Float], Float),
        "mathClamp" => ("float_clamp", &[Float, Float, Float], Float),
        "@math.clampInt" => ("int_clamp", &[Int, Int, Int], Int),
        "mathSqrt" => ("float_sqrt", &[Float], Float),
        "toString" => ("to_string", &[Any], Text),
        "error" => ("user_error", &[Any], Void),
        "textCodePointAt" => ("text_code_point_at", &[Text, Int], Int),
        "textFromCodePoint" => ("text_from_code_point", &[Int], Text),
        "textContains" => ("text_contains", &[Text, Text], Bool),
        "textFind" => (
            "text_find",
            &[Text, Text],
            Type::Optional(super::scope::Scalar::Int),
        ),
        "textSlice" if arity == 2 => ("text_tail", &[Text, Int], Text),
        "textSlice" => ("text_slice", &[Text, Int, Int], Text),
        "textReplace" => ("text_replace", &[Text, Text, Text], Text),
        "textTrim" => ("text_trim", &[Text], Text),
        "textLower" => ("text_lower", &[Text], Text),
        "textUpper" => ("text_upper", &[Text], Text),
        "textSplit" => ("text_split", &[Text, Text], Array),
        "readFile" => ("read_file", &[Text], Text),
        "writeFile" => ("write_file", &[Text, Text], Bool),
        "fileExists" => ("file_exists", &[Text], Bool),
        "createDirectory" => ("create_directory", &[Text], Bool),
        "removePath" => ("remove_path", &[Text], Bool),
        "listDirectory" => ("list_directory", &[Text], Array),
        "osName" => ("os_name", &[], Text),
        "osArchitecture" => ("os_architecture", &[], Text),
        "osWorkingDirectory" => ("working_directory", &[], Text),
        "terminalIsInteractive" => ("terminal_interactive", &[], Bool),
        "terminalSupportsColor" => ("terminal_color", &[], Bool),
        "processEnv" => ("process_env", &[Text], Any),
        "timeNow" => ("time_now", &[], Int),
        "clockMs" => ("clock_ms", &[], Int),
        "sleep" => ("sleep", &[Int], Void),
        "wait" => ("wait", &[Int], Void),
        "timeSleep" => ("time_sleep", &[Int], Void),
        "profileLog" => ("profile_log", &[Text, Any], Void),
        "gcStats" => ("gc_stats", &[], Text),
        "collectGarbage" => ("collect_garbage", &[], Void),
        "push" | "enqueue" => ("push", &[Array, Any], Void),
        "pop" => ("pop", &[Array], Any),
        "keys" => ("keys", &[Object], Array),
        "unique" => ("unique", &[Array], Array),
        "sort" | "bubbleSort" if arity == 2 => ("sort_with", &[Array, Any], Array),
        "sort" | "bubbleSort" => ("sorted", &[Array], Array),
        "createQueue" => ("create_queue", &[], Array),
        "dequeue" => ("dequeue", &[Array], Any),
        "peekQueue" => ("peek_queue", &[Array], Any),
        "queueIsEmpty" => ("queue_is_empty", &[Array], Bool),
        "map" => ("array_map", &[Array, Any], Array),
        "filter" => ("array_filter", &[Array, Any], Array),
        "reduce" => ("array_reduce", &[Array, Any, Any], Any),
        "find" => ("array_find", &[Array, Any], Any),
        "any" => ("array_any", &[Array, Any], Bool),
        "all" => ("array_all", &[Array, Any], Bool),
        "call" => ("apply", &[Any, Array], Any),
        "measure" => ("measure", &[Any], Float),
        "guiWindow" => ("gui_window", &[Text, Int, Int], Int),
        "guiRow" => ("gui_row", &[Int], Int),
        "guiColumn" => ("gui_column", &[Int], Int),
        "guiText" => ("gui_text", &[Int, Text], Int),
        "guiInput" => ("gui_input", &[Int, Text], Int),
        "guiCheckbox" => ("gui_checkbox", &[Int, Text, Any], Int),
        "guiSetChecked" => ("gui_set_checked", &[Int, Bool], Void),
        "guiPanel" => ("gui_panel", &[Int], Int),
        "guiSetText" => ("gui_set_text", &[Int, Text], Void),
        "guiRead" => ("gui_read", &[Int], Text),
        "guiButton" => ("gui_button", &[Int, Text, Any], Int),
        "guiAfter" => ("gui_after", &[Int, Any], Int),
        "guiOnLifecycle" => ("gui_on_lifecycle", &[Any], Int),
        "guiUnsubscribe" => ("gui_unsubscribe", &[Int], Void),
        "guiDraw" => ("gui_draw", &[Int, Array, Text], Int),
        "guiIcon" => ("gui_icon", &[Text], Void),
        "guiRun" => ("gui_run", &[], Void),
        "guiQuit" => ("gui_quit", &[], Void),
        _ => extra_builtins::signature(name, arity)
            .or_else(|| scientific_builtins::signature(name))
            .or_else(|| service_builtins::signature(name, arity))?,
    })
}
