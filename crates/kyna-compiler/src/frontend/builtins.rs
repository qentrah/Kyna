#[path="extra_builtins.rs"]
mod extra_builtins;
#[path="scientific_builtins.rs"]
mod scientific_builtins;
#[path="service_builtins.rs"]
mod service_builtins;
use super::expressions::Value;
use super::lexer::Token;
use super::{Diagnostic, Expr, Type};

/// The runtime name is always selected from this compiler-owned catalog.
#[derive(Debug, Clone, Copy)]
pub struct Builtin {
    pub runtime: &'static str,
}
impl Builtin {
    pub fn gui(self) -> bool {
        self.runtime.starts_with("gui_")
    }
    pub fn needs_session(self) -> bool {
        matches!(
            self.runtime,
            "gui_button"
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

pub(super) fn namespace_builtin(namespace: &str, member: &str) -> Option<&'static str> {
    Some(match (namespace, member) {
        ("os", "name") => "osName",
        ("os", "cwd") => "osWorkingDirectory",
        ("os", "architecture") => "osArchitecture",
        ("terminal", "interactive") => "terminalIsInteractive",
        ("terminal", "supportsColor") => "terminalSupportsColor",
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
        ("gui", "read") => "guiRead",
        ("gui", "button") => "guiButton",
        ("gui", "after") => "guiAfter",
        ("gui", "run") => "guiRun",
        ("gui", "quit") => "guiQuit",
        ("gui", "icon") => "guiIcon",
        ("gui", "onLifecycle") => "guiOnLifecycle",
        ("gui", "unsubscribe") => "guiUnsubscribe",
        ("gui", "draw") => "guiDraw",
        ("collections","sort")=>"sort",("collections","unique")=>"unique",
        _ => return service_builtins::namespace(namespace,member).or_else(||extra_builtins::namespace(namespace,member)),
    })
}

pub(super) fn call(name: Token<'_>, args: Vec<Value>) -> Result<Value, Diagnostic> {
    use Type::{Any, Array, Bool, Float, Int, Object, Text, Void};
    if name.text == "argInt" {
        let [arg]: [Value; 1] = args
            .try_into()
            .map_err(|_| name.error("argInt expects one argument"))?;
        return Ok(Value::new(
            Expr::ArgInt(Box::new(arg.require(Int, name)?)),
            Int,
        ));
    }
    if matches!(name.text, "log" | "print") {
        let values = args.into_iter().map(Value::boxed).collect();
        return Ok(Value::new(
            Expr::Builtin(Builtin { runtime: "log" }, values),
            Void,
        ));
    }
    let (runtime, params, result): (&str, &[Type], Type) = match name.text {
        "len" => ("value_len", &[Any], Int),
        "typeOf" => ("type_of", &[Any], Text),
        "toString" => ("to_string", &[Any], Text),
        "error" => ("user_error", &[Any], Void),
        "textContains" => ("text_contains", &[Text, Text], Bool),
        "textFind" => ("text_find", &[Text, Text], Any),
        "textSlice" if args.len() == 2 => ("text_tail", &[Text, Int], Text),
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
        "collectGarbage" => ("collect_garbage", &[], Void),
        "push" | "enqueue" => ("push", &[Array, Any], Void),
        "pop" => ("pop", &[Array], Any),
        "keys" => ("keys", &[Object], Array),
        "unique" => ("unique", &[Array], Array),
        "sort" | "bubbleSort" if args.len() == 2 => ("sort_with", &[Array, Any], Array),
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
        "guiRead" => ("gui_read", &[Int], Text),
        "guiButton" => ("gui_button", &[Int, Text, Any], Int),
        "guiAfter" => ("gui_after", &[Int, Any], Int),
        "guiOnLifecycle" => ("gui_on_lifecycle", &[Any], Int),
        "guiUnsubscribe" => ("gui_unsubscribe", &[Int], Void),
        "guiDraw" => ("gui_draw", &[Int, Array, Text], Int),
        "guiIcon" => ("gui_icon", &[Text], Void),
        "guiRun" => ("gui_run", &[], Void),
        "guiQuit" => ("gui_quit", &[], Void),
        _ => extra_builtins::signature(name.text,args.len()).or_else(||scientific_builtins::signature(name.text)).or_else(||service_builtins::signature(name.text,args.len())).ok_or_else(||name.error(format!("unknown function '{}'",name.text)))?,
    };
    if params.len() != args.len() {
        return Err(name.error(format!("incorrect argument count for '{}'", name.text)));
    }
    let operands = args
        .into_iter()
        .zip(params)
        .map(|(a, t)| a.require(*t, name))
        .collect::<Result<_, _>>()?;
    Ok(Value::new(
        Expr::Builtin(Builtin { runtime }, operands),
        result,
    ))
}
