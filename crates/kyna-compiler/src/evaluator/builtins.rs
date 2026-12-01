use kyna_runtime::{self as rt, Globals, Value};

// The function signature determines how each operand leaves the tagged representation.
macro_rules! functions {
    ($name:expr,$args:expr; $( $fun:ident($($arg:ident),*) ),* $(,)?) => {
        match $name {
            $(stringify!($fun) => {
                let [$($arg),*] = $args.try_into().unwrap_or_else(|_: Vec<Value>| unreachable!("checked builtin arity"));
                rt::$fun($(rt::coerce($arg)),*).into()
            }),*
            _ => rt::fail("KREPL1001",&format!("builtin '{}' requires the native build runner",$name)),
        }
    };
}
pub(super) fn invoke(name: &str, g: &Globals, d: usize, args: Vec<Value>) -> Value {
    match name {
        "log" => return rt::log(args).into(),
        "array_concat" => return rt::array_concat(args).into(),
        "array_map" | "array_filter" | "array_find" | "array_any" | "array_all" | "sort_with"
        | "apply" => {
            let [a, f] = args
                .try_into()
                .unwrap_or_else(|_: Vec<Value>| unreachable!());
            return match name {
                "array_map" => rt::array_map(g, d, rt::coerce(a), f).into(),
                "array_filter" => rt::array_filter(g, d, rt::coerce(a), f).into(),
                "array_find" => rt::array_find(g, d, rt::coerce(a), f),
                "array_any" => rt::array_any(g, d, rt::coerce(a), f).into(),
                "array_all" => rt::array_all(g, d, rt::coerce(a), f).into(),
                "sort_with" => rt::sort_with(g, d, rt::coerce(a), f).into(),
                _ => rt::apply(g, d, a, rt::coerce(f)),
            };
        }
        "array_reduce" => {
            let [a, f, z] = args
                .try_into()
                .unwrap_or_else(|_: Vec<Value>| unreachable!());
            return rt::array_reduce(g, d, rt::coerce(a), f, z);
        }
        "measure" => {
            let [f] = args
                .try_into()
                .unwrap_or_else(|_: Vec<Value>| unreachable!());
            return rt::measure(g, d, f).into();
        }
        _ => (),
    }
    functions!(name,args;
        array_push(a,v),array_last(a),array_get(a,i),array_set(a,i,v),array_contains(a,v),array_index(a,v),
        array_clear(a),array_reverse(a),array_join_plain(a),array_join(a,s),array_copy(a),array_tail(a,s),array_slice(a,s,e),
        value_len(v),type_of(v),to_string(v),user_error(v),text_contains(s,n),text_find(s,n),text_tail(s,i),
        text_slice(s,i,j),text_replace(s,n,r),text_trim(s),text_lower(s),text_upper(s),text_split(s,n),
        read_file(p),write_file(p,s),file_exists(p),create_directory(p),remove_path(p),list_directory(p),
        os_name(),os_architecture(),working_directory(),terminal_interactive(),terminal_color(),process_env(k),
        time_now(),clock_ms(),sleep(n),wait(n),time_sleep(n),profile_log(s,n),gc_stats(),collect_garbage(),
        push(a,v),pop(a),keys(o),unique(a),sorted(a),create_queue(),dequeue(a),peek_queue(a),queue_is_empty(a),
        log_color(c,s),create_api_store(a),copy_file(s,d),process_run(s)
    )
}
