use super::{
    emit_array_index, emit_boxed, emit_expr, emit_scalar_initializer, local_array_slot,
    local_arrays, rust_type, scalar_without_mutation, Expr, Source, Stmt, Type,
};
use std::fmt::Write;

fn emit_guard(out: &mut Source, body: &[Stmt]) {
    out.uses_error_handlers = true;
    let old = out.frame.guarded;
    let outer_loops = std::mem::take(&mut out.frame.loops);
    out.frame.guarded = true;
    out.push_str("rt::guard_with_trace(|| {");
    emit_statements(out, body);
    out.push_str("rt::Flow::Next})");
    out.frame.guarded = old;
    out.frame.loops = outer_loops;
}
fn emit_try(out: &mut Source, body: &[Stmt], catch: &Option<(usize, Vec<Stmt>)>, finally: &[Stmt]) {
    out.push_str("{let mut flow=");
    emit_guard(out, body);
    out.push(';');
    if let Some((slot, body)) = catch {
        write!(out, "if let rt::Flow::Throw(mut v{slot})=flow.0 {{").unwrap();
        if out.frame.cells.contains(slot) {
            write!(out, "let v{slot}=rt::capture(v{slot});").unwrap();
        }
        out.push_str("flow=");
        emit_guard(out, body);
        out.push_str(";}");
    }
    if !finally.is_empty() {
        out.push_str("match ");
        emit_guard(out, finally);
        out.push_str(" {(rt::Flow::Next,_)=>{},other=>flow=other}");
    }
    out.push_str(
        "match flow.0 {rt::Flow::Next=>{},rt::Flow::Throw(e)=>rt::propagate_error(e,flow.1),",
    );
    for id in out.frame.loops.clone() {
        write!(out,"rt::Flow::Break({id})=>break 'loop{id},rt::Flow::Continue({id})=>break 'iteration{id},").unwrap();
    }
    if out.frame.guarded {
        out.push_str("other=>return other,");
    } else {
        if let Some(t) = out.frame.result {
            write!(
                out,
                "rt::Flow::Return(v)=>return rt::coerce::<{}>(v),",
                rust_type(&t)
            )
            .unwrap();
        }
        out.push_str("_=>unreachable!(),");
    }
    out.push_str("}}\n");
}
pub(super) fn emit_statements(out: &mut Source, statements: &[Stmt]) {
    for statement in statements {
        let expr = match statement {
            Stmt::Site(index) => {
                out.referenced_sites[*index] = true;
                writeln!(out, "if TRACE {{ rt::at(SITE{index}); }}").unwrap();
                continue;
            }
            Stmt::Throw(e) => {
                out.push_str("rt::throw_value(");
                emit_boxed(out, e);
                out.push_str(");");
                continue;
            }
            Stmt::Try {
                body,
                catch,
                finally,
            } => {
                emit_try(out, body, catch, finally);
                continue;
            }
            Stmt::LetScalarArray(slot, element, entries) => {
                if let Some(storage) = out.frame.local_arrays.get(slot) {
                    let ty = rust_type(element);
                    if storage.can_resize || entries.len() > 32 {
                        write!(out, "let mut v{slot}: Vec<{ty}> = vec![").unwrap();
                    } else {
                        write!(out, "let mut v{slot}: [{ty}; {}] = [", entries.len()).unwrap();
                    }
                    for entry in entries {
                        emit_scalar_initializer(out, entry);
                        out.push(',');
                    }
                    out.push_str("];\n");
                } else {
                    emit_statements(out, &[Stmt::Let(*slot, Expr::Array(entries.clone()))]);
                }
                continue;
            }
            Stmt::Let(i, e) if out.frame.cells.contains(i) => {
                write!(out, "let v{i}=rt::capture(").unwrap();
                emit_expr(out, e);
                out.push_str(");");
                continue;
            }
            Stmt::Assign(i, e) if out.frame.cells.contains(i) => {
                out.push_str("{let new_value=");
                emit_expr(out, e);
                write!(out, ";v{i}.set(new_value);}}").unwrap();
                continue;
            }
            Stmt::Return(e) if out.frame.guarded => {
                out.push_str("return rt::Flow::Return(");
                emit_boxed(out, e);
                out.push_str(");");
                continue;
            }
            Stmt::ReturnVoid if out.frame.guarded => {
                out.push_str("return rt::Flow::Return(rt::Null.into());");
                continue;
            }
            Stmt::Break(id) if out.frame.guarded && !out.frame.loops.contains(id) => {
                write!(out, "return rt::Flow::Break({id});").unwrap();
                continue;
            }
            Stmt::Continue(id) if out.frame.guarded && !out.frame.loops.contains(id) => {
                write!(out, "return rt::Flow::Continue({id});").unwrap();
                continue;
            }
            Stmt::AssignGlobal(id, expr) if out.private_scalars.contains_key(id) => {
                write!(out, "g{id} = ").unwrap();
                emit_scalar_initializer(out, expr);
                out.push_str(";\n");
                continue;
            }
            Stmt::DefineGlobal(id, expr) | Stmt::AssignGlobal(id, expr) => {
                write!(out, "globals.set({id},").unwrap();
                emit_boxed(out, expr);
                out.push_str(");\n");
                continue;
            }
            Stmt::ReturnVoid => {
                out.push_str("return rt::Null;\n");
                continue;
            }
            Stmt::SetIndex(x, k, Expr::BoxValue(v), true, Some(ty @ (Type::Int | Type::Float))) => {
                if let Some(slot) = local_array_slot(out, x) {
                    out.push_str("{let key=");
                    emit_expr(out, k);
                    out.push_str(";let item=");
                    emit_expr(out, v);
                    writeln!(out, ";rt::local_scalar_write(&mut v{slot},key,item);}}").unwrap();
                } else {
                    let write = match ty {
                        Type::Int => "array_index_write_int",
                        Type::Float => "array_index_write_float",
                        _ => unreachable!(),
                    };
                    emit_array_index(out, write, x, k, scalar_without_mutation(v));
                    out.push(',');
                    emit_expr(out, v);
                    out.push_str(");\n");
                }
                continue;
            }
            Stmt::SetIndex(x, k, v, true, _) => {
                emit_array_index(out, "array_index_write", x, k, false);
                out.push(',');
                emit_boxed(out, v);
                out.push_str(");\n");
                continue;
            }
            Stmt::SetIndex(x, k, v, false, _) => {
                out.push_str("rt::set_index(");
                emit_boxed(out, x);
                out.push(',');
                emit_boxed(out, k);
                out.push(',');
                emit_boxed(out, v);
                out.push_str(");\n");
                continue;
            }
            Stmt::SetMember(x, k, v) => {
                out.push_str("rt::set_member(");
                emit_boxed(out, x);
                write!(out, ",{k:?},").unwrap();
                emit_boxed(out, v);
                out.push_str(");\n");
                continue;
            }
            Stmt::Let(index, expr) => {
                write!(out, "let mut v{index} = ").unwrap();
                expr
            }
            Stmt::Assign(index, value) => {
                write!(out, "v{index} = ").unwrap();
                value
            }
            Stmt::Block(body) => {
                local_arrays::emit_block(out, body);
                continue;
            }
            Stmt::Loop {
                id,
                condition,
                step,
                body,
            } => {
                let cached = super::loop_arrays::stable(condition.as_ref(), step.as_deref(), body);
                if !cached.is_empty() {
                    out.push('{');
                    for slot in &cached {
                        writeln!(
                            out,
                            "let cached{slot}=std::cell::OnceCell::<rt::Array>::new();"
                        )
                        .unwrap();
                    }
                }
                let outer = std::mem::replace(&mut out.frame.cached_arrays, cached);
                writeln!(
                    out,
                    "'loop{id}: loop {{ if HAS_FUTURES {{ rt::loop_checkpoint(globals,depth); }}"
                )
                .unwrap();
                if let Some(condition) = condition {
                    out.push_str("if !(");
                    emit_expr(out, condition);
                    writeln!(out, ") {{ break 'loop{id}; }}").unwrap();
                }
                // Leaving the iteration block always reaches this loop's step,
                // including a continue that targets it from an inner loop.
                writeln!(out, "'iteration{id}: {{").unwrap();
                out.frame.loops.push(*id);
                emit_statements(out, body);
                out.frame.loops.pop();
                out.push_str("}\n");
                if let Some(step) = step {
                    emit_statements(out, std::slice::from_ref(step.as_ref()));
                }
                out.push_str("}\n");
                if !out.frame.cached_arrays.is_empty() {
                    out.push_str("}\n");
                }
                out.frame.cached_arrays = outer;
                continue;
            }
            Stmt::Break(id) => {
                writeln!(out, "break 'loop{id};").unwrap();
                continue;
            }
            Stmt::Continue(id) => {
                writeln!(out, "break 'iteration{id};").unwrap();
                continue;
            }
            Stmt::Return(expr) => {
                out.push_str("return ");
                expr
            }
            Stmt::If(condition, then_body, else_body) => {
                if super::selection::emit(out, condition, then_body, else_body).is_some() {
                    continue;
                }
                if else_body.is_empty()
                    && local_arrays::emit_conditional_write(out, condition, then_body)
                {
                    continue;
                }
                out.push_str("if ");
                emit_expr(out, condition);
                out.push_str(" {\n");
                emit_statements(out, then_body);
                out.push_str("} else {\n");
                emit_statements(out, else_body);
                out.push_str("}\n");
                continue;
            }
            Stmt::Print(args) => {
                // Evaluate every argument before writing the line, just as a native call does.
                out.push_str("println!(\"");
                for index in 0..args.len() {
                    if index > 0 {
                        out.push(' ');
                    }
                    out.push_str("{}");
                }
                out.push('"');
                for arg in args {
                    out.push(',');
                    emit_expr(out, arg);
                }
                out.push_str(");\n");
                continue;
            }
            Stmt::Eval(expr) => expr,
        };
        emit_expr(out, expr);
        out.push_str(";\n");
    }
}
