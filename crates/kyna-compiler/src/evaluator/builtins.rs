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
    #[cfg(feature = "interactive")]
    if name.starts_with("service_") || name.starts_with("geometry_") || name.starts_with("ml_") {
        if name == "service_fetch_url_async" {
            return rt::service_fetch_url_async(g, d, rt::coerce(args.into_iter().next().unwrap()));
        }
        if name == "service_fetch_async" {
            let [url, options] = args.try_into().unwrap_or_else(|_| unreachable!());
            return rt::service_fetch_async(g, d, rt::coerce(url), rt::coerce(options));
        }
        return functions!(name,args;
            service_json_parse(s),service_json_decode(s,o),service_json_prepare(o),service_json_stringify(v),service_read_json(s),service_write_json(p,v),
            service_toml_parse(s),service_toml_stringify(o),service_xml_parse(s),service_xml_stringify(o),
            service_fetch_url(s),service_fetch(s,o),service_try_url(s),service_try_fetch(s,o),service_response_text(o),
            service_request_url(s),service_request(s,o),
            service_response_json(o),service_http_get(s),service_parse_ip(s),service_db(s,q),service_db_params(s,q,p),service_db_transaction(s,p),
            service_sha256(s),service_info(s),service_warn(s),service_error(s),service_info_fields(s,f),
            service_warn_fields(s,f),service_error_fields(s,f),service_reply_options(b,o),service_reply(b),
            service_reply_json_status(v,s),service_reply_json(v),service_redirect_status(u,s),service_redirect(u),
            service_server(),service_server_options(o),geometry_orientation(a,b,c),geometry_distance(a,b),
            geometry_intersection(a,b,c,e),geometry_hull(a),geometry_load_mesh(p),geometry_inspect_mesh(h),
            geometry_volume(h),ml_train(x,y),ml_predict(h,x),ml_dispose(h)
        );
    }
    #[cfg(feature = "interactive-gui")]
    if name.starts_with("gui_") {
        match name {
            "gui_after" => {
                let [ms, f] = args
                    .try_into()
                    .unwrap_or_else(|_: Vec<Value>| unreachable!());
                return rt::gui_after(g, d, rt::coerce(ms), f).into();
            }
            "gui_checkbox" | "gui_button" => {
                let [p, t, f] = args
                    .try_into()
                    .unwrap_or_else(|_: Vec<Value>| unreachable!());
                let create = if name == "gui_checkbox" {
                    rt::gui_checkbox
                } else {
                    rt::gui_button
                };
                return create(g, d, rt::coerce(p), rt::coerce(t), f).into();
            }
            "gui_on_lifecycle" => {
                let [f] = args
                    .try_into()
                    .unwrap_or_else(|_: Vec<Value>| unreachable!());
                return rt::gui_on_lifecycle(g, d, f).into();
            }
            _ => (),
        }
        return functions!(name,args;gui_window(t,w,h),gui_row(p),gui_column(p),gui_input(p,t),gui_text(p,t),
            gui_set_checked(h,v),gui_panel(p),gui_set_text(h,t),gui_read(h),gui_icon(p),gui_unsubscribe(h),gui_draw(p,pts,c),gui_run(),gui_quit());
    }
    match name {
        "yield_task" => return rt::yield_task(g, d).into(),
        "read_file_async" => {
            return rt::read_file_async(g, d, rt::coerce(args.into_iter().next().unwrap()))
        }
        "write_file_async" => {
            let [p, s] = args.try_into().unwrap_or_else(|_| unreachable!());
            return rt::write_file_async(g, d, rt::coerce(p), rt::coerce(s));
        }
        "delay" => return rt::delay(g, d, rt::coerce(args.into_iter().next().unwrap())),
        "schedule" => return rt::schedule(g, d, args.into_iter().next().unwrap()),
        "cancel" => return rt::cancel(g, d, args.into_iter().next().unwrap()).into(),
        "run_next" => return rt::run_next(g, d).into(),
        "run_tasks" => return rt::run_tasks(g, d).into(),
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
        utf8_encode(s),utf8_decode(b),bytes_from_array(a),bytes_to_array(b),to_u64(v),to_i64(v),to_f32(v),to_f64(v),negate_single(v),
        array_push(a,v),array_last(a),array_get(a,i),array_set(a,i,v),array_contains(a,v),array_index(a,v),
        array_clear(a),array_reverse(a),array_join_plain(a),array_join(a,s),array_copy(a),array_tail(a,s),array_slice(a,s,e),
        value_len(v),type_of(v),to_string(v),float_sqrt(v),float_sin(v),
        float_atan2(y,x),float_exp(v),float_acos(v),float_floor(v),float_abs(v),int_abs(v),float_max(a,b),int_max(a,b),
        float_cos(v),float_clamp(v,l,h),int_clamp(v,l,h),int_div(a,b),user_error(v),text_from_code_point(n),text_code_point_at(s,i),text_contains(s,n),text_find(s,n),text_tail(s,i),
        text_slice(s,i,j),text_replace(s,n,r),text_trim(s),text_lower(s),text_upper(s),text_split(s,n),
        read_file(p),write_file(p,s),file_exists(p),create_directory(p),remove_path(p),list_directory(p),
        os_name(),os_architecture(),working_directory(),terminal_interactive(),terminal_color(),process_env(k),
        time_now(),clock_ms(),sleep(n),wait(n),time_sleep(n),profile_log(s,n),gc_stats(),collect_garbage(),
        push(a,v),pop(a),keys(o),unique(a),sorted(a),create_queue(),dequeue(a),peek_queue(a),queue_is_empty(a),
        log_color(c,s),create_api_store(a),copy_file(s,d),process_run(s)
    )
}
