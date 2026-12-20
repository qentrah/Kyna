//! Emits Rust from checked Kyna operations.
use crate::frontend::{BinaryOp, Comparison, Expr, Function, PrivateBinding, Program, Stmt, Type};
use std::fmt::Write;
mod expressions;
use expressions::{
    emit_array_index, emit_boxed, emit_expr, local_array_slot, scalar_without_mutation,
    without_site,
};
mod selection;
mod statements;
use statements::emit_statements;
mod integers;
mod literals;
mod local_arrays;
mod loop_arrays;
use literals::{fold_literal, Literal};
mod native;
pub(crate) use native::wasm;
pub(crate) use native::{build, export_gui, mir};

#[derive(Clone, Copy)]
enum CallWrapper {
    Apply,
    Value,
}

#[derive(Default)]
struct Source {
    linked: bool,
    code: String,
    referenced_sites: Vec<bool>,
    call_wrappers: Vec<Option<CallWrapper>>,
    wasm: bool,
    host_imports: bool,
    gui: bool,
    science: bool,
    services: bool,
    observes_heap: bool,
    uses_error_handlers: bool,
    futures: bool,
    private_scalars: std::collections::BTreeMap<usize, PrivateBinding>,
    frame: Frame,
}
#[derive(Default)]
struct Frame {
    array_params: std::collections::BTreeSet<usize>,
    cached_arrays: std::collections::BTreeSet<usize>,
    cells: std::collections::BTreeSet<usize>,
    loops: Vec<usize>,
    local_arrays: std::collections::BTreeMap<usize, local_arrays::LocalArray>,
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
        write!(out, "let mut v{i}=").unwrap();
        emit_coercion(out, *t, |out| out.push_str("args.next().unwrap()"));
        out.push(';');
    }
    write!(out, "rt::Value::from((||->{}{{", rust_type(&f.result)).unwrap();
    let outer = std::mem::take(&mut out.frame);
    emit_function_body(out, f);
    out.frame = outer;
    out.push_str("})()) })}");
}

fn emit_function_body(out: &mut Source, f: &Function) {
    // Wasm export lookup still needs the exact linked symbol.
    let name = if out.linked {
        crate::frontend::display_name(&f.name)
    } else {
        &f.name
    };
    writeln!(out, "let _frame=TRACE.then(|| rt::frame({name:?}));").unwrap();
    out.frame = Frame {
        cells: f.cells.clone(),
        array_params: f
            .params
            .iter()
            .enumerate()
            .filter_map(|(i, ty)| {
                (matches!(ty, Type::Array | Type::List(_)) && !f.cells.contains(&i)).then_some(i)
            })
            .collect(),
        local_arrays: if out.observes_heap {
            Default::default()
        } else {
            local_arrays::analyze(&f.body, &f.cells)
        },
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
// These expressions have already been coerced to the declared binding type.
fn emit_scalar_initializer(out: &mut Source, value: &Expr) {
    if let Expr::BoxValue(inner) = value {
        emit_expr(out, inner);
    } else {
        emit_expr(out, value);
    }
}

fn emit_coercion(out: &mut Source, ty: Type, emit_value: impl FnOnce(&mut Source)) {
    if matches!(ty, Type::U64 | Type::F32 | Type::Bytes) {
        out.push_str("rt::coerce_union(");
        emit_value(out);
        write!(out, ", &[{:?}])", ty.to_string()).unwrap();
    } else if let Type::Narrow(width) = ty {
        out.push_str("rt::checked_width(");
        emit_value(out);
        write!(out, ",{},{})", width.bits, width.signed).unwrap();
    } else if matches!(ty, Type::Optional(_)) {
        out.push_str("rt::coerce_optional(");
        emit_value(out);
        write!(out, ",{:?})", ty.to_string()).unwrap();
    } else if ty == Type::Num {
        out.push_str("rt::coerce_num(");
        emit_value(out);
        out.push(')');
    } else {
        write!(out, "rt::coerce::<{}>(", rust_type(&ty)).unwrap();
        emit_value(out);
        out.push(')');
    }
}

fn rust_type(ty: &Type) -> &'static str {
    match ty {
        Type::U64
        | Type::F32
        | Type::Bytes
        | Type::Future(_)
        | Type::Parameter(_)
        | Type::Any
        | Type::Optional(_)
        | Type::Num
        | Type::Func(_)
        | Type::Union(_) => "rt::Value",
        Type::Null | Type::Void => "rt::Null",
        Type::Array | Type::List(_) => "rt::Array",
        Type::Char => "char",
        Type::Enum(_) | Type::Object | Type::Class(_) | Type::Record(_) => "rt::Object",
        Type::Int | Type::Narrow(_) => "i64",
        Type::Float => "rt::Float",
        Type::Bool => "bool",
        Type::Text => "rt::Text",
    }
}

fn emit(program: &Program) -> Source {
    emit_program(program, false)
}
fn emit_library(program: &Program) -> Source {
    emit_program(program, true)
}
fn emit_program(program: &Program, library: bool) -> Source {
    let mut out = Source {
        linked: program.linked,
        wasm: library,
        referenced_sites: vec![false; program.sites.len()],
        call_wrappers: vec![None; program.functions.len()],
        observes_heap: local_arrays::observes_heap(program),
        ..Source::default()
    };
    for (id, function) in program.functions.iter().enumerate() {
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
    if library {
        out.push_str("fn initialize<const TRACE: bool>(globals:&rt::Globals){let depth:usize=0;\n");
    } else {
        out.push_str("fn main() { rt::run_module(run::<false>, run::<true>) }\n");
        out.push_str("fn run<const TRACE: bool>(globals:&rt::Globals) {\nlet depth:usize=0;\n");
    }
    out.frame = Frame {
        cells: program.cells.clone(),
        local_arrays: if out.observes_heap {
            Default::default()
        } else {
            local_arrays::analyze(&program.body, &program.cells)
        },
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
    out.push_str("}\n");
    for (id, function) in program.functions.iter().enumerate() {
        let Some(wrapper) = out.call_wrappers[id] else {
            continue;
        };
        let n = function.params.len();
        if matches!(wrapper, CallWrapper::Value) {
            writeln!(
                out,
                "fn func{id}<const TRACE: bool>() -> rt::Value {{ rt::Value::Function({id},{n},apply{id}::<TRACE>) }}"
            )
            .unwrap();
        }
        writeln!(out, "fn apply{id}<const TRACE: bool>(globals:&rt::Globals,depth:usize,args:impl IntoIterator<Item=rt::Value,IntoIter:ExactSizeIterator>)->rt::Value {{").unwrap();
        writeln!(
            out,
            "let mut args=args.into_iter(); rt::arity({n},args.len());"
        )
        .unwrap();
        write!(out, "rt::Value::from(f{id}::<TRACE>(globals,depth,").unwrap();
        for ty in &function.params {
            emit_coercion(&mut out, *ty, |out| out.push_str("args.next().unwrap()"));
            out.push(',');
        }
        out.push_str(")) }\n");
    }
    // Separate constants let the linker drop the locations of unused functions.
    let mut files = std::collections::BTreeMap::new();
    for (id, site) in program.sites.iter().enumerate() {
        if !out.referenced_sites[id] {
            continue;
        }
        let next_file = files.len();
        let file = *files.entry(site.file.as_str()).or_insert_with(|| {
            writeln!(out, "const SITE_FILE{next_file}:&str = {:?};", site.file).unwrap();
            next_file
        });
        writeln!(
            out,
            "const SITE{id}:&rt::Site = &rt::Site{{file:SITE_FILE{file},start:{},end:{},line:{},column:{}}};",
            site.start, site.end, site.line, site.column
        )
        .unwrap();
    }
    let futures = out.futures;
    writeln!(out, "const HAS_FUTURES:bool={futures};").unwrap();
    out
}

impl Source {
    fn append_runtime(&mut self) {
        self.push_str("mod rt {\n");
        self.push_str(kyna_runtime::RUNTIME_SOURCE);
        if self.host_imports {
            self.push_str(include_str!("backend/native/wasm/host.rs.in"));
        }
        if self.services {
            self.push_str(kyna_runtime::SERVICES_SOURCE);
        }
        if self.science {
            self.push_str(kyna_runtime::SCIENCE_SOURCE);
        }
        if self.gui {
            self.push_str(kyna_runtime::GUI_SOURCE);
        }
        self.push_str("\n}\n");
    }
}

#[test]
fn standalone_startup_uses_the_runtime_and_wasm_keeps_host_state() {
    let program = crate::frontend::parse("var data = []; push(data, 1);").unwrap();
    let native = emit(&program);
    assert!(native
        .code
        .contains("rt::run_module(run::<false>, run::<true>)"));
    assert!(!native.code.contains("Globals::default()"));
    let library = emit_library(&program);
    assert!(!library.code.contains("rt::run_module("));
    assert!(library
        .code
        .contains("fn initialize<const TRACE: bool>(globals:&rt::Globals)"));
}
