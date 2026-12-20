use super::{
    emit_closure, emit_coercion, emit_statements, fold_literal, integers, local_arrays, BinaryOp,
    CallWrapper, Comparison, Expr, Literal, Source, Type,
};
use std::fmt::Write;

fn emit_list(out: &mut Source, args: &[Expr]) {
    for arg in args {
        emit_expr(out, arg);
        out.push(',');
    }
}
pub(super) fn emit_boxed(out: &mut Source, value: &Expr) {
    out.push_str("rt::Value::from(");
    emit_expr(out, value);
    out.push(')');
}
pub(super) fn without_site(mut expr: &Expr) -> &Expr {
    while let Expr::At(_, inner) = expr {
        expr = inner;
    }
    expr
}

mod immediate;
use immediate::{emit_fetch_text, emit_immediate_len};

pub(super) fn emit_expr(out: &mut Source, expr: &Expr) {
    if let Some(literal) = fold_literal(expr) {
        match literal {
            Literal::Int(value) => write!(out, "{value}i64").unwrap(),
            Literal::Bool(value) => write!(out, "{value}").unwrap(),
        }
        return;
    }
    match expr {
        Expr::At(site, expr) => {
            if integers::emit_at(out, expr, *site) {
                return;
            }
            out.referenced_sites[*site] = true;
            write!(
                out,
                "{{let _operation=TRACE.then(|| rt::operation(SITE{site}));"
            )
            .unwrap();
            emit_expr(out, expr);
            out.push('}');
        }
        Expr::SelfClosure => out.push_str("this.clone()"),
        Expr::Closure(f, captures) => emit_closure(out, f, captures),
        Expr::Null => out.push_str("rt::Null"),
        Expr::Global(id) if out.private_scalars.contains_key(id) => {
            write!(out, "rt::Value::from(g{id}.clone())").unwrap()
        }
        Expr::Global(id) => write!(out, "globals.get({id})").unwrap(),
        Expr::Block(body, value) => {
            out.push('{');
            emit_statements(out, body);
            emit_expr(out, value);
            out.push('}');
        }
        Expr::Array(values) => {
            out.push_str("rt::array(vec![");
            emit_list(out, values);
            out.push_str("])");
        }
        Expr::Instance(name, fields, methods) => {
            write!(out, "rt::instance({name:?},vec![").unwrap();
            emit_fields(out, fields);
            out.push_str("],vec![");
            for (name, id) in methods {
                out.call_wrappers[*id] = Some(CallWrapper::Value);
                write!(out, "({name:?},func{id}::<TRACE>()),").unwrap();
            }
            out.push_str("])");
        }
        Expr::Object(fields) => {
            out.push_str("rt::object(vec![");
            emit_fields(out, fields);
            out.push_str("])");
        }
        Expr::BoxValue(e) => emit_boxed(out, e),
        Expr::CheckUnion(arms, e) => {
            out.push_str("rt::coerce_union(");
            emit_expr(out, e);
            write!(out, ", &{arms:?})").unwrap();
        }
        Expr::UnboxValue(ty, e) => {
            if let Expr::Global(id) = e.as_ref() {
                if matches!(ty, Type::Array | Type::List(_)) {
                    write!(out, "globals.get_array({id})").unwrap();
                    return;
                }
                if out
                    .private_scalars
                    .get(id)
                    .is_some_and(|binding| binding.ty == *ty)
                {
                    write!(out, "g{id}.clone()").unwrap();
                    return;
                }
            }
            if let Expr::Index(array, key, true) = e.as_ref() {
                if let Some(slot) = local_array_slot(out, array) {
                    out.push_str("{let key=");
                    emit_expr(out, key);
                    write!(out, ";rt::local_scalar_read(&v{slot},key)}}").unwrap();
                    return;
                }
                let scalar_reader = match ty {
                    Type::Int => Some("array_index_int"),
                    Type::Float => Some("array_index_float"),
                    _ => None,
                };
                if let Some(reader) = scalar_reader {
                    emit_array_index(out, reader, array, key, true);
                    out.push(')');
                    return;
                }
            }
            emit_coercion(out, *ty, |out| emit_expr(out, e));
        }
        Expr::Index(x, k, true) => {
            emit_array_index(out, "array_index_value", x, k, true);
            out.push(')');
        }
        Expr::Index(x, k, false) => {
            out.push_str("rt::index(");
            emit_boxed(out, x);
            out.push(',');
            emit_boxed(out, k);
            out.push(')');
        }
        Expr::OptionalMember(x, k) => {
            out.push_str("rt::optional_member(");
            emit_boxed(out, x);
            write!(out, ",{k:?})").unwrap();
        }
        Expr::Member(x, k) => {
            out.push_str("rt::member(");
            emit_boxed(out, x);
            write!(out, ",{k:?})").unwrap();
        }
        Expr::Function(id) => {
            out.call_wrappers[*id] = Some(CallWrapper::Value);
            write!(out, "func{id}::<TRACE>()").unwrap();
        }
        Expr::Defer(f, args) => {
            out.futures = true;
            out.uses_error_handlers = true;
            out.push_str("rt::defer_call(globals,");
            emit_expr(out, f);
            out.push_str(",vec![");
            emit_list(out, args);
            out.push_str("])");
        }
        Expr::Invoke(f, args) => {
            if args.is_empty() && !out.observes_heap && emit_fetch_text(out, f) {
                return;
            }
            if let Expr::Global(slot) = f.as_ref() {
                if let Some(id) = out.private_scalars.get(slot).and_then(|b| b.fixed_function) {
                    out.call_wrappers[id].get_or_insert(CallWrapper::Apply);
                    write!(out, "apply{id}::<TRACE>(globals,depth+1,[").unwrap();
                    emit_list(out, args);
                    out.push_str("])");
                    return;
                }
            }
            out.push_str("rt::invoke(globals,");
            emit_boxed(out, f);
            out.push_str(",depth+1,vec![");
            emit_list(out, args);
            out.push_str("])");
        }
        Expr::DynamicBinary(op, a, b) => match op {
            BinaryOp::Compare(c) => emit_compare(out, c, a, b),
            BinaryOp::Add => emit_binary(out, "dynamic_add", a, b),
            BinaryOp::Sub => emit_binary(out, "dynamic_sub", a, b),
            BinaryOp::Mul => emit_binary(out, "dynamic_mul", a, b),
            BinaryOp::Div => emit_binary(out, "dynamic_div", a, b),
            BinaryOp::Rem => emit_binary(out, "dynamic_rem", a, b),
        },
        Expr::Uint(n) => write!(out, "rt::Value::Uint({n}u64)").unwrap(),
        Expr::Char(c) => write!(out, "{c:?}").unwrap(),
        Expr::Int(_) | Expr::Bool(_) => unreachable!("literals are emitted above"),
        Expr::Text(value) => write!(out, "rt::Text::from({value:?})").unwrap(),
        Expr::Float(value) => {
            write!(out, "rt::Float(f64::from_bits({}))", value.to_bits()).unwrap()
        }
        Expr::FloatAdd(a, b) => emit_binary(out, "float_add", a, b),
        Expr::FloatSub(a, b) => emit_binary(out, "float_sub", a, b),
        Expr::FloatMul(a, b) => emit_binary(out, "float_mul", a, b),
        Expr::Concat(a, b) => {
            out.push_str("rt::Text::from(format!(\"{}{}\", ");
            emit_expr(out, a);
            out.push(',');
            emit_expr(out, b);
            out.push_str("))");
        }
        Expr::If(condition, yes, no) => {
            out.push_str("(if ");
            emit_expr(out, condition);
            out.push_str(" { ");
            emit_expr(out, yes);
            out.push_str(" } else { ");
            emit_expr(out, no);
            out.push_str(" })");
        }
        Expr::Builtin(builtin, args) => {
            if builtin.runtime == "value_len" && emit_immediate_len(out, args) {
                return;
            }
            if let Some((slot, operation)) = local_arrays::array_builtin(builtin.runtime, args) {
                if out.frame.local_arrays.contains_key(&slot) {
                    use local_arrays::ArrayBuiltin;
                    match operation {
                        ArrayBuiltin::Len => write!(out, "(v{slot}.len() as i64)").unwrap(),
                        ArrayBuiltin::Pop | ArrayBuiltin::Last => {
                            let method = match operation {
                                ArrayBuiltin::Pop => "pop()",
                                _ => "last().copied()",
                            };
                            write!(out, "v{slot}.{method}.map(rt::Value::from).unwrap_or(rt::Value::Null(rt::Null))").unwrap();
                        }
                        ArrayBuiltin::Get(index) => {
                            out.push_str("{let key=");
                            emit_expr(out, index);
                            write!(out, ";rt::local_scalar_get(&v{slot},key)}}").unwrap();
                        }
                        ArrayBuiltin::Push(value) => {
                            out.push_str("{let item=");
                            emit_expr(out, value);
                            write!(out, ";v{slot}.push(item);rt::Null}}").unwrap();
                        }
                    }
                    return;
                }
            }
            let deferred = builtin.runtime.ends_with("_async");
            out.uses_error_handlers |= deferred || builtin.runtime == "delay";
            if out.wasm
                && (builtin.gui()
                    || ["service_", "ml_", "geometry_"]
                        .iter()
                        .any(|prefix| builtin.runtime.starts_with(prefix))
                    || matches!(
                        builtin.runtime,
                        "read_file"
                            | "write_file"
                            | "file_exists"
                            | "remove_path"
                            | "create_directory"
                            | "list_directory"
                            | "read_file_async"
                            | "write_file_async"
                    ))
            {
                out.host_imports = true;

                let call = if deferred {
                    "host_future(globals,"
                } else {
                    "host_call("
                };
                let name = builtin
                    .runtime
                    .strip_suffix("_async")
                    .unwrap_or(builtin.runtime);
                emit_coercion(out, builtin.result, |out| {
                    write!(out, "rt::{call}{name:?},vec![").unwrap();
                    for arg in args {
                        emit_boxed(out, arg);
                        out.push(',');
                    }
                    out.push_str("])");
                });
                return;
            }
            out.gui |= builtin.gui();
            out.services |= builtin.runtime.starts_with("service_");
            out.science |=
                builtin.runtime.starts_with("ml_") || builtin.runtime.starts_with("geometry_");
            write!(out, "rt::{}(", builtin.runtime).unwrap();
            if builtin.needs_session() {
                out.push_str("globals,depth,");
            }
            if matches!(builtin.runtime, "log" | "array_concat") {
                out.push_str("vec![");
            }
            emit_list(out, args);
            if matches!(builtin.runtime, "log" | "array_concat") {
                out.push(']');
            }
            out.push(')');
        }
        Expr::Local(index) if out.frame.cells.contains(index) => {
            write!(out, "v{index}.get()").unwrap()
        }
        Expr::Local(index) => write!(out, "v{index}.clone()").unwrap(),
        Expr::Call(index, arguments) => {
            write!(out, "f{index}::<TRACE>(globals,depth + 1,").unwrap();
            for arg in arguments {
                emit_expr(out, arg);
                out.push(',');
            }
            out.push(')');
        }
        Expr::ArgInt(index) => {
            out.push_str("rt::argument_int(");
            emit_expr(out, index);
            out.push(')');
        }
        Expr::ToFloat(value) => {
            out.push_str("rt::Float((");
            emit_expr(out, value);
            out.push_str(") as f64)");
        }
        Expr::Not(value) => {
            out.push_str("!(");
            emit_expr(out, value);
            out.push(')');
        }
        Expr::Compare(c, a, b, _) => emit_compare(out, c, a, b),
        Expr::And(a, b) => emit_infix(out, "&&", a, b),
        Expr::Or(a, b) => emit_infix(out, "||", a, b),
        Expr::Div(a, b) => emit_binary(out, "divide", a, b),
        Expr::Add(..) | Expr::Sub(..) | Expr::Mul(..) | Expr::Rem(..) => {
            integers::emit(out, expr, None);
        }
    }
}

// Borrow a destination local only when evaluation cannot replace its handle.
pub(super) fn scalar_without_mutation(expr: &Expr) -> bool {
    match expr {
        Expr::At(_, inner) => scalar_without_mutation(inner),
        Expr::Int(_) | Expr::Float(_) | Expr::Local(_) => true,
        Expr::ToFloat(v) | Expr::UnboxValue(_, v) => scalar_without_mutation(v),
        Expr::Index(a, b, true)
        | Expr::FloatAdd(a, b)
        | Expr::FloatSub(a, b)
        | Expr::FloatMul(a, b)
        | Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Rem(a, b) => scalar_without_mutation(a) && scalar_without_mutation(b),
        _ => false,
    }
}

pub(super) fn local_array_slot(out: &Source, expr: &Expr) -> Option<usize> {
    match expr {
        Expr::Local(slot) if out.frame.local_arrays.contains_key(slot) => Some(*slot),
        _ => None,
    }
}

pub(super) fn emit_array_index(
    out: &mut Source,
    method: &str,
    array: &Expr,
    key: &Expr,
    borrow_local: bool,
) {
    if let Some(slot) = super::loop_arrays::global_array(array)
        .filter(|slot| out.frame.cached_arrays.contains(slot))
    {
        // A skipped loop or untaken branch must never read an uninitialized global.
        write!(
            out,
            "rt::{method}(cached{slot}.get_or_init(||rt::coerce(globals.get({slot}))),"
        )
        .unwrap();
        emit_expr(out, key);
        return;
    }
    write!(out, "rt::{method}(&(").unwrap();
    // Rust borrows an uncaptured local directly. Other expressions still
    // produce an owned temporary before the key expression is evaluated.
    match array {
        Expr::Local(index)
            if matches!(key, Expr::Local(_) | Expr::Int(_))
                && borrow_local
                && !out.frame.cells.contains(index) =>
        {
            write!(out, "v{index}").unwrap();
        }
        _ => emit_expr(out, array),
    }
    out.push_str("),");
    emit_expr(out, key);
}

mod operators;
use operators::*;
