//! Emits Rust from checked operations and links a standalone host executable.
use crate::frontend::{BinaryOp, Comparison, Expr, Function, PrivateBinding, Program, Stmt, Type};
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Source {
    code: String,
    gui: bool,
    science: bool,
    services: bool,
    private_scalars: std::collections::BTreeMap<usize, PrivateBinding>,
    frame: Frame,
}
#[derive(Default)]
struct Frame {
    cells: std::collections::BTreeSet<usize>,
    loops: Vec<usize>,
    guarded: bool,
    result: Option<Type>,
}
impl std::ops::Deref for Source {
    type Target = String;
    fn deref(&self) -> &String {
        &self.code
    }
}
impl std::ops::DerefMut for Source {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.code
    }
}

fn emit_list(out: &mut Source, args: &[Expr]) {
    for arg in args {
        emit_expr(out, arg);
        out.push(',');
    }
}
fn emit_boxed(out: &mut Source, value: &Expr) {
    out.push_str("rt::Value::from(");
    emit_expr(out, value);
    out.push(')');
}
fn emit_expr(out: &mut Source, expr: &Expr) {
    match expr {
        Expr::At(site, expr) => {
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
        Expr::UnboxValue(ty, e) => {
            if let Expr::Global(id) = e.as_ref() {
                if out
                    .private_scalars
                    .get(id)
                    .is_some_and(|binding| binding.ty == *ty)
                {
                    write!(out, "g{id}.clone()").unwrap();
                    return;
                }
            }
            if *ty == Type::Int {
                if let Expr::Index(array, key, true) = e.as_ref() {
                    emit_array_index(out, "array_index_int", array, key, true);
                    out.push(')');
                    return;
                }
            }
            write!(out, "rt::coerce::<{}>(", rust_type(ty)).unwrap();
            emit_expr(out, e);
            out.push(')');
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
        Expr::Member(x, k) => {
            out.push_str("rt::member(");
            emit_boxed(out, x);
            write!(out, ",{k:?})").unwrap();
        }
        Expr::Function(id) => write!(out, "func{id}::<TRACE>()").unwrap(),
        Expr::Invoke(f, args) => {
            if let Expr::Global(slot) = f.as_ref() {
                if let Some(id) = out.private_scalars.get(slot).and_then(|b| b.fixed_function) {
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
        Expr::Char(c) => write!(out, "{c:?}").unwrap(),
        Expr::Int(value) => write!(out, "{value}i64").unwrap(),
        Expr::Bool(value) => write!(out, "{value}").unwrap(),
        Expr::Text(value) => write!(out, "rt::Text::from({value:?})").unwrap(),
        Expr::Float(value) => {
            write!(out, "rt::Float(f64::from_bits({}))", value.to_bits()).unwrap()
        }
        Expr::FloatAdd(a, b) => emit_binary(out, "float_add", a, b),
        Expr::FloatSub(a, b) => emit_binary(out, "float_sub", a, b),
        Expr::FloatMul(a, b) => emit_binary(out, "float_mul", a, b),
        Expr::Rem(a, b) => emit_binary(out, "remainder", a, b),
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
        Expr::Compare(c, a, b) => emit_compare(out, c, a, b),
        Expr::And(a, b) => emit_infix(out, "&&", a, b),
        Expr::Or(a, b) => emit_infix(out, "||", a, b),
        Expr::Div(a, b) => emit_binary(out, "divide", a, b),
        Expr::Add(a, b) => emit_binary(out, "add", a, b),
        Expr::Sub(a, b) => emit_binary(out, "subtract", a, b),
        Expr::Mul(a, b)
            if matches!((a.as_ref(), b.as_ref()),
            (Expr::Local(i), Expr::Local(j)) if i == j) =>
        {
            out.push_str("rt::square(");
            emit_expr(out, a);
            out.push(')');
        }
        Expr::Mul(a, b) => emit_binary(out, "multiply", a, b),
    }
}

// Borrow a destination local only when evaluation cannot replace its handle.
fn scalar_without_mutation(expr: &Expr) -> bool {
    match expr {
        Expr::At(_, inner) => scalar_without_mutation(inner),
        Expr::Int(_) | Expr::Local(_) => true,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Rem(a, b) => {
            scalar_without_mutation(a) && scalar_without_mutation(b)
        }
        _ => false,
    }
}

fn emit_array_index(out: &mut Source, method: &str, array: &Expr, key: &Expr, borrow_local: bool) {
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

fn emit_fields(out: &mut Source, fields: &[(String, Expr)]) {
    for (name, expr) in fields {
        write!(out, "(rt::Text::from({name:?}),").unwrap();
        emit_expr(out, expr);
        out.push_str("),");
    }
}
fn emit_compare(out: &mut Source, comparison: &Comparison, a: &Expr, b: &Expr) {
    let operator = match comparison {
        Comparison::Eq => "==",
        Comparison::Ne => "!=",
        Comparison::Lt => "<",
        Comparison::Le => "<=",
        Comparison::Gt => ">",
        Comparison::Ge => ">=",
    };
    emit_infix(out, operator, a, b);
}

fn emit_infix(out: &mut Source, op: &str, a: &Expr, b: &Expr) {
    out.push('(');
    emit_expr(out, a);
    write!(out, " {op} ").unwrap();
    emit_expr(out, b);
    out.push(')');
}

fn emit_binary(out: &mut Source, op: &str, a: &Expr, b: &Expr) {
    write!(out, "rt::{op}(").unwrap();
    emit_expr(out, a);
    out.push(',');
    emit_expr(out, b);
    out.push(')');
}

fn emit_closure(out: &mut Source, f: &Function, captures: &[(usize, usize)]) {
    let n = f.params.len();
    out.push('{');
    for (outer, inner) in captures {
        write!(out, "let cap{inner}=v{outer}.clone();").unwrap();
    }
    write!(out, "rt::closure({n},vec![").unwrap();
    for (_, id) in captures {
        write!(out, "cap{id}.id(),").unwrap();
    }
    out.push_str("],");
    write!(out,"move |this,globals,depth,args| {{rt::arity({n},args.len());rt::check_call_depth(depth);let mut args=args.into_iter();").unwrap();
    for (_, inner) in captures {
        write!(out, "let v{inner}=cap{inner}.clone();").unwrap();
    }
    for (i, t) in f.params.iter().enumerate() {
        write!(
            out,
            "let mut v{i}=rt::coerce::<{}>(args.next().unwrap());",
            rust_type(t)
        )
        .unwrap();
    }
    write!(out, "rt::Value::from((||->{}{{", rust_type(&f.result)).unwrap();
    let outer = std::mem::take(&mut out.frame);
    emit_function_body(out, f);
    out.frame = outer;
    out.push_str("})()) })}");
}

fn emit_function_body(out: &mut Source, f: &Function) {
    writeln!(out, "let _frame=TRACE.then(|| rt::frame({:?}));", f.name).unwrap();
    out.frame = Frame {
        cells: f.cells.clone(),
        result: Some(f.result),
        ..Frame::default()
    };
    for i in 0..f.params.len() {
        if f.cells.contains(&i) {
            write!(out, "let v{i}=rt::capture(v{i});").unwrap();
        }
    }
    emit_statements(out, &f.body);
    if matches!(f.result, Type::Void | Type::Null) {
        out.push_str("rt::Null\n");
    } else {
        out.push_str("unreachable!(\"checked function fell through\")\n");
    }
}
fn emit_guard(out: &mut Source, body: &[Stmt]) {
    let old = out.frame.guarded;
    let outer_loops = std::mem::take(&mut out.frame.loops);
    out.frame.guarded = true;
    out.push_str("rt::guard(|| {");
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
        write!(out, "if let rt::Flow::Throw(mut v{slot})=flow {{").unwrap();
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
        out.push_str(" {rt::Flow::Next=>{},other=>flow=other}");
    }
    out.push_str("match flow {rt::Flow::Next=>{},rt::Flow::Throw(e)=>rt::raise_error(e),");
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
fn emit_statements(out: &mut Source, statements: &[Stmt]) {
    for statement in statements {
        let expr = match statement {
            Stmt::Site(index) => {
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
            Stmt::SetIndex(x, k, Expr::BoxValue(v), true, Some(Type::Int)) => {
                emit_array_index(
                    out,
                    "array_index_write_int",
                    x,
                    k,
                    scalar_without_mutation(v),
                );
                out.push(',');
                emit_expr(out, v);
                out.push_str(");\n");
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
                out.push_str("{\n");
                emit_statements(out, body);
                out.push_str("}\n");
                continue;
            }
            Stmt::Loop {
                id,
                condition,
                step,
                body,
            } => {
                writeln!(out, "'loop{id}: loop {{").unwrap();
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

// These expressions have already been coerced to the declared binding type.
fn emit_scalar_initializer(out: &mut Source, value: &Expr) {
    if let Expr::BoxValue(inner) = value {
        emit_expr(out, inner);
    } else {
        emit_expr(out, value);
    }
}

fn rust_type(ty: &Type) -> &'static str {
    match ty {
        Type::Any | Type::Optional(_) | Type::Num | Type::Func(_) | Type::Union(_) => "rt::Value",
        Type::Null | Type::Void => "rt::Null",
        Type::Array | Type::List(_) => "rt::Array",
        Type::Char => "char",
        Type::Object | Type::Class(_) | Type::Record(_) => "rt::Object",
        Type::Int => "i64",
        Type::Float => "rt::Float",
        Type::Bool => "bool",
        Type::Text => "rt::Text",
    }
}

fn emit(program: &Program) -> Source {
    let mut out = Source::default();
    // Separate constants let the linker drop the locations of unused functions.
    for (id, site) in program.sites.iter().enumerate() {
        writeln!(
            out,
            "const SITE{id}:rt::Site = rt::Site{{file:{:?},start:{},end:{},line:{},column:{}}};",
            site.file, site.start, site.end, site.line, site.column
        )
        .unwrap();
    }
    for (id, function) in program.functions.iter().enumerate() {
        let n = function.params.len();
        writeln!(
            out,
            "fn func{id}<const TRACE: bool>() -> rt::Value {{ rt::Value::Function({id},{n},apply{id}::<TRACE>) }}"
        )
        .unwrap();
        writeln!(out, "fn apply{id}<const TRACE: bool>(globals:&rt::Globals,depth:usize,args:impl IntoIterator<Item=rt::Value,IntoIter:ExactSizeIterator>)->rt::Value {{").unwrap();
        writeln!(
            out,
            "let mut args=args.into_iter(); rt::arity({n},args.len());"
        )
        .unwrap();
        write!(out, "rt::Value::from(f{id}::<TRACE>(globals,depth,").unwrap();
        for ty in &function.params {
            write!(
                out,
                "rt::coerce::<{}>(args.next().unwrap()),",
                rust_type(ty)
            )
            .unwrap();
        }
        out.push_str(")) }\n");
        write!(
            out,
            "fn f{id}<const TRACE: bool>(globals:&rt::Globals, depth: usize,"
        )
        .unwrap();
        for (param, ty) in function.params.iter().enumerate() {
            write!(out, "mut v{param}: {},", rust_type(ty)).unwrap();
        }
        writeln!(out, ") -> {} {{", rust_type(&function.result)).unwrap();
        out.push_str("rt::check_call_depth(depth);\n");
        emit_function_body(&mut out, function);
        out.push_str("}\n");
    }
    // Select tracing once at process entry so plain-text execution pays no
    // per-operation stack bookkeeping. Both paths use the same checked IR.
    out.push_str("#[cold] #[inline(never)] fn traced() { run::<true>() }\n");
    out.push_str("fn main() { if rt::json_diagnostics() { traced() } else { run::<false>() } }\n");
    out.push_str("fn run<const TRACE: bool>() {\nlet _frame=TRACE.then(|| rt::frame(\"<module>\"));let depth:usize=0;let globals=&rt::Globals::default();\n");
    out.frame = Frame {
        cells: program.cells.clone(),
        ..Frame::default()
    };
    for stmt in &program.body {
        if let Stmt::DefineGlobal(id, value) = stmt {
            if let Some(binding) = program.private_scalars.get(id) {
                writeln!(out, "let mut g{id}: {} = ", rust_type(&binding.ty)).unwrap();
                emit_scalar_initializer(&mut out, value);
                out.push_str(";\n");
                // Enable direct reads only after an executed module initializer.
                out.private_scalars.insert(*id, *binding);
                continue;
            }
        }
        emit_statements(&mut out, std::slice::from_ref(stmt));
    }
    out.push_str("}\nmod rt {\n");
    out.push_str(kyna_runtime::RUNTIME_SOURCE);
    if out.services {
        out.push_str(include_str!("services_adapter.rs.in"));
    }
    if out.science {
        out.push_str(include_str!("science_adapter.rs.in"));
    }
    if out.gui {
        out.push_str(include_str!("gui_adapter.rs.in"));
    }
    out.push_str("\n}\n");
    out
}

// Build beside the final output, so atomic publication works across mount points.
struct BuildDir(PathBuf);

impl BuildDir {
    fn create(parent: &Path) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".ky-build-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err),
            }
        }
    }
}

impl Drop for BuildDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn build(program: &Program, output: &Path) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = BuildDir::create(parent).map_err(|err| {
        format!(
            "cannot create build directory in {}: {err}",
            parent.display()
        )
    })?;
    let source = work.0.join("program.rs");
    let binary = work
        .0
        .join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let generated = emit(program);
    if generated.gui || generated.science || generated.services {
        crate::gui_project::build(
            &work.0,
            &generated.code,
            &binary,
            generated.gui,
            generated.science,
            generated.services,
        )?;
        return fs::rename(binary, output)
            .map_err(|err| format!("cannot publish {}: {err}", output.display()));
    }
    fs::write(&source, generated.code)
        .map_err(|err| format!("cannot write generated code: {err}"))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let result = Command::new(rustc)
        .args([
            "--edition=2021",
            "--crate-name",
            "kyna_app",
            "-C",
            "opt-level=2",
            "-o",
        ])
        .arg(&binary)
        .arg("--")
        .arg(&source)
        .output()
        .map_err(|err| format!("cannot start rustc for the native build: {err}"))?;
    if !result.status.success() {
        return Err(format!(
            "native compilation failed ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    fs::rename(binary, output).map_err(|err| format!("cannot publish {}: {err}", output.display()))
}

pub(crate) fn export_gui(program: &Program, directory: &Path) -> Result<(), String> {
    let generated = emit(program);
    if !generated.gui {
        return Err("GUI project export requires a GUI application".into());
    }
    if directory.exists()
        && directory
            .read_dir()
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err("GUI export directory must be empty".into());
    }
    crate::gui_project::write(
        directory,
        &generated.code,
        generated.gui,
        generated.science,
        generated.services,
    )
    .map_err(|e| e.to_string())
}

pub(crate) fn mir(program: &Program) -> Result<String, String> {
    let generated = emit(program);
    let work = BuildDir::create(&std::env::temp_dir()).map_err(|e| e.to_string())?;
    let listing = work.0.join("program.mir");
    let emit_arg = format!("--emit=mir={}", listing.display());
    let output = if generated.gui || generated.science || generated.services {
        crate::gui_project::write(
            &work.0,
            &generated.code,
            generated.gui,
            generated.science,
            generated.services,
        )
        .map_err(|e| e.to_string())?;
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        Command::new(cargo)
            .current_dir(&work.0)
            .args([
                "rustc",
                "--locked",
                "--release",
                "--bin",
                "kyna_app",
                "--jobs",
                "2",
                "--target-dir",
            ])
            .arg(crate::gui_project::cache_dir()?)
            .arg("--")
            .arg(emit_arg)
            .output()
    } else {
        let source = work.0.join("program.rs");
        fs::write(&source, generated.code).map_err(|e| e.to_string())?;
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        Command::new(rustc)
            .args([
                "--edition=2021",
                "--crate-name",
                "kyna_app",
                "-C",
                "opt-level=2",
            ])
            .arg(emit_arg)
            .arg("--")
            .arg(source)
            .output()
    }
    .map_err(|e| format!("cannot start MIR compiler: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "MIR inspection failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    fs::read_to_string(listing).map_err(|e| e.to_string())
}
