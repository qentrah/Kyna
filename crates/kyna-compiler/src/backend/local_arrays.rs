//! Select numeric arrays whose handles are never observed outside supported operations.
use super::{emit_expr, fold_literal, without_site, Literal, Source};
use crate::frontend::{Comparison, Expr, IntegerComparison, Program, Stmt, Type};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

mod binary;
mod dot;
mod integer;
mod rows;
mod scaled_add;
mod slices;
mod windows;

pub(super) struct LocalArray {
    pub element: Type,
    pub can_resize: bool,
}

pub(super) enum ArrayBuiltin<'a> {
    Len,
    Pop,
    Last,
    Push(&'a Expr),
    Get(&'a Expr),
}

pub(super) fn array_builtin<'a>(
    runtime: &str,
    args: &'a [Expr],
) -> Option<(usize, ArrayBuiltin<'a>)> {
    let (array, operation) = match (runtime, args) {
        ("value_len", [Expr::BoxValue(array)]) => (array.as_ref(), ArrayBuiltin::Len),
        ("pop", [array]) => (array, ArrayBuiltin::Pop),
        ("array_get", [array, index]) => (array, ArrayBuiltin::Get(index)),
        ("array_last", [array]) => (array, ArrayBuiltin::Last),
        ("push", [array, Expr::BoxValue(value)]) => (array, ArrayBuiltin::Push(value)),
        _ => return None,
    };
    let Expr::Local(slot) = array else {
        return None;
    };
    Some((*slot, operation))
}

pub(super) fn analyze(body: &[Stmt], captures: &BTreeSet<usize>) -> BTreeMap<usize, LocalArray> {
    let mut usage = Usage::default();
    usage.statements(body);
    usage
        .candidates
        .into_iter()
        .filter(|(slot, _)| !captures.contains(slot) && !usage.escapes.contains(slot))
        .map(|(slot, element)| {
            (
                slot,
                LocalArray {
                    element,
                    can_resize: usage.resized.contains(&slot),
                },
            )
        })
        .collect()
}

// Heap counters expose even otherwise-private array allocations. Disable this
// optimization throughout a program if any function can expose the counters.
pub(super) fn observes_heap(program: &Program) -> bool {
    let mut usage = Usage::default();
    usage.statements(&program.body);
    for function in &program.functions {
        usage.statements(&function.body);
    }
    usage.observes_heap
}

#[derive(Default)]
struct Usage {
    candidates: BTreeMap<usize, Type>,
    resized: BTreeSet<usize>,
    escapes: BTreeSet<usize>,
    observes_heap: bool,
}

impl Usage {
    fn statements(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::LetScalarArray(slot, ty, entries) => {
                self.candidates.insert(*slot, *ty);
                self.expressions(entries);
            }
            Stmt::Assign(slot, value) => {
                self.escapes.insert(*slot);
                self.expression(value);
            }
            Stmt::SetIndex(
                Expr::Local(_),
                index,
                Expr::BoxValue(value),
                true,
                Some(Type::Int | Type::Float),
            ) => {
                self.expression(index);
                self.expression(value);
            }
            Stmt::SetIndex(container, index, value, _, _) => {
                self.expression(container);
                self.expression(index);
                self.expression(value);
            }
            Stmt::SetMember(container, _, value) => {
                self.expression(container);
                self.expression(value);
            }
            Stmt::Loop {
                condition,
                step,
                body,
                ..
            } => {
                if let Some(condition) = condition {
                    self.expression(condition);
                }
                if let Some(step) = step {
                    self.statement(step);
                }
                self.statements(body);
            }
            Stmt::Try {
                body,
                catch,
                finally,
            } => {
                self.statements(body);
                if let Some((_, catch)) = catch {
                    self.statements(catch);
                }
                self.statements(finally);
            }
            Stmt::If(condition, yes, no) => {
                self.expression(condition);
                self.statements(yes);
                self.statements(no);
            }
            Stmt::Block(body) => self.statements(body),
            Stmt::Let(_, value)
            | Stmt::DefineGlobal(_, value)
            | Stmt::AssignGlobal(_, value)
            | Stmt::Eval(value)
            | Stmt::Return(value)
            | Stmt::Throw(value) => self.expression(value),
            Stmt::Print(args) => self.expressions(args),
            Stmt::Site(_) | Stmt::ReturnVoid | Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }

    fn expressions(&mut self, args: &[Expr]) {
        for arg in args {
            self.expression(arg);
        }
    }

    fn expression(&mut self, expr: &Expr) {
        match expr {
            Expr::Local(slot) => {
                self.escapes.insert(*slot);
            }
            Expr::UnboxValue(Type::Int | Type::Float, inner) => {
                if let Expr::Index(array, index, true) = inner.as_ref() {
                    if matches!(array.as_ref(), Expr::Local(_)) {
                        self.expression(index);
                        return;
                    }
                }
                self.expression(inner);
            }
            Expr::Builtin(builtin, args) => {
                self.observes_heap |= builtin.runtime == "gc_stats";
                match array_builtin(builtin.runtime, args) {
                    Some((slot, ArrayBuiltin::Push(value))) => {
                        self.resized.insert(slot);
                        self.expression(value);
                    }
                    Some((_, ArrayBuiltin::Get(index))) => self.expression(index),
                    Some((slot, ArrayBuiltin::Pop)) => {
                        self.resized.insert(slot);
                    }
                    Some((_, ArrayBuiltin::Len | ArrayBuiltin::Last)) => {}
                    None => self.expressions(args),
                }
            }
            Expr::Closure(function, captures) => {
                self.escapes
                    .extend(captures.iter().map(|&(outer, _)| outer));
                if !self.observes_heap {
                    let mut nested = Usage::default();
                    nested.statements(&function.body);
                    self.observes_heap = nested.observes_heap;
                }
            }
            Expr::Invoke(function, args) => {
                self.expression(function);
                self.expressions(args);
            }
            Expr::Call(_, args) | Expr::Array(args) => self.expressions(args),
            Expr::Object(fields) | Expr::Instance(_, fields, _) => {
                for (_, value) in fields {
                    self.expression(value);
                }
            }
            Expr::Block(statements, value) => {
                self.statements(statements);
                self.expression(value);
            }
            Expr::If(condition, yes, no) => {
                self.expression(condition);
                self.expression(yes);
                self.expression(no);
            }
            Expr::Index(a, b, _)
            | Expr::DynamicBinary(_, a, b)
            | Expr::Compare(_, a, b, _)
            | Expr::FloatAdd(a, b)
            | Expr::FloatSub(a, b)
            | Expr::FloatMul(a, b)
            | Expr::Rem(a, b)
            | Expr::Concat(a, b)
            | Expr::And(a, b)
            | Expr::Or(a, b)
            | Expr::Div(a, b)
            | Expr::Add(a, b)
            | Expr::Sub(a, b)
            | Expr::Mul(a, b) => {
                self.expression(a);
                self.expression(b);
            }
            Expr::At(_, inner)
            | Expr::Member(inner, _)
            | Expr::OptionalMember(inner, _)
            | Expr::BoxValue(inner)
            | Expr::UnboxValue(_, inner)
            | Expr::Not(inner)
            | Expr::ToFloat(inner)
            | Expr::ArgInt(inner) => self.expression(inner),
            Expr::Function(_)
            | Expr::SelfClosure
            | Expr::Global(_)
            | Expr::Null
            | Expr::Int(_)
            | Expr::Float(_)
            | Expr::Bool(_)
            | Expr::Char(_)
            | Expr::Text(_) => {}
        }
    }
}

struct ArrayLoop<'a> {
    pub array: usize,
    pub limit: &'a Expr,
    pub operation: ArrayOperation,
}

enum ArrayOperation {
    Fill(i64),
    Append(i64),
    AppendRange,
    Copy(usize),
    ShiftLeft,
}

struct CountedLoop<'a> {
    pub counter: usize,
    pub limit: &'a Expr,
    pub length_source: Option<usize>,
    pub body: &'a [Stmt],
}

fn indexed_loop<'a>(block: &'a [Stmt], out: &Source) -> Option<(&'a Expr, CountedLoop<'a>)> {
    let arrays = &out.frame.local_arrays;
    let [Stmt::Let(counter, init), Stmt::Loop {
        condition: Some(condition),
        step: Some(step),
        body,
        ..
    }] = block
    else {
        return None;
    };
    let Expr::Compare(Comparison::Lt, index, limit, IntegerComparison::BothIntegers) =
        without_site(condition)
    else {
        return None;
    };
    if !matches!(index.as_ref(), Expr::Local(slot) if slot == counter) {
        return None;
    }
    let length_source = match without_site(limit) {
        Expr::Local(slot) if slot != counter => None,
        Expr::Builtin(builtin, args) => {
            let (array, ArrayBuiltin::Len) = array_builtin(builtin.runtime, args)? else {
                return None;
            };
            arrays.get(&array)?;
            Some(array)
        }
        _ if matches!(fold_literal(limit), Some(Literal::Int(_))) => None,
        _ => return None,
    };
    let Stmt::Assign(slot, increment) = step.as_ref() else {
        return None;
    };
    if out.frame.cells.contains(counter)
        || slot != counter
        || !matches!(without_site(increment), Expr::Add(index, one)
            if matches!(index.as_ref(), Expr::Local(slot) if slot == counter)
                && matches!(one.as_ref(), Expr::Int(1)))
    {
        return None;
    }
    Some((
        init,
        CountedLoop {
            counter: *counter,
            limit,
            length_source,
            body,
        },
    ))
}

fn float_read(expr: &Expr) -> Option<(usize, &Expr)> {
    let Expr::UnboxValue(Type::Float, read) = without_site(expr) else {
        return None;
    };
    let Expr::Index(array, key, true) = without_site(read) else {
        return None;
    };
    let Expr::Local(slot) = array.as_ref() else {
        return None;
    };
    Some((*slot, key))
}

fn array_loop<'a>(
    counted: &CountedLoop<'a>,
    arrays: &BTreeMap<usize, LocalArray>,
) -> Option<ArrayLoop<'a>> {
    let CountedLoop {
        counter,
        limit,
        length_source,
        body,
    } = counted;
    let (array, operation) = match single_statement(body)? {
        Stmt::SetIndex(
            Expr::Local(array),
            Expr::Local(index),
            Expr::BoxValue(value),
            true,
            Some(ty @ (Type::Int | Type::Float)),
        ) if index == counter && arrays.get(array)?.element == *ty => {
            let operation = match without_site(value) {
                Expr::Int(value) if *ty == Type::Int => ArrayOperation::Fill(*value),
                Expr::UnboxValue(read_ty, read) if read_ty == ty => {
                    let Expr::Index(source, key, true) = read.as_ref() else {
                        return None;
                    };
                    let Expr::Local(source) = source.as_ref() else {
                        return None;
                    };
                    if source == array {
                        if !matches!(without_site(key), Expr::Add(index, one)
                            if matches!(index.as_ref(), Expr::Local(slot) if slot == counter)
                                && matches!(one.as_ref(), Expr::Int(1)))
                        {
                            return None;
                        }
                        ArrayOperation::ShiftLeft
                    } else {
                        if arrays.get(source)?.element != *ty
                            || !matches!(key.as_ref(), Expr::Local(slot) if slot == counter)
                        {
                            return None;
                        }
                        ArrayOperation::Copy(*source)
                    }
                }
                _ => return None,
            };
            (*array, operation)
        }
        Stmt::Eval(expr) => {
            let Expr::Builtin(builtin, arguments) = without_site(expr) else {
                return None;
            };
            let Some((array, ArrayBuiltin::Push(value))) =
                array_builtin(builtin.runtime, arguments)
            else {
                return None;
            };
            if *length_source == Some(array) || arrays.get(&array)?.element != Type::Int {
                return None;
            }
            let operation = match value {
                Expr::Int(value) => ArrayOperation::Append(*value),
                Expr::Local(slot) if slot == counter => ArrayOperation::AppendRange,
                _ => return None,
            };
            (array, operation)
        }
        _ => return None,
    };
    Some(ArrayLoop {
        array,
        limit,
        operation,
    })
}

// Keep the original block for tracing and failed guards. A search replaces
// only the zero initializer, so its first possible match runs the original loop.
pub(super) fn emit_block(out: &mut Source, body: &[Stmt]) {
    if let Some((init, counted)) = indexed_loop(body, out) {
        if slices::indexed(out, init, &counted).is_none() && matches!(init, Expr::Int(0)) {
            if integer::search(out, &counted).is_some() {
                super::emit_statements(out, &body[1..]);
                out.push_str("}\n");
                return;
            }
            emit_guard(out, &counted);
        }
    } else if slices::shift(out, body).is_none() && slices::fill_run(out, body).is_none() {
        binary::emit(out, body);
    }
    out.push_str("{\n");
    super::emit_statements(out, body);
    out.push_str("}\n");
}

fn emit_guard(out: &mut Source, counted: &CountedLoop<'_>) {
    if slices::histogram(out, counted).is_some()
        || integer::reduction(out, counted).is_some()
        || rows::emit(out, counted).is_some()
        || dot::emit(out, counted).is_some()
        || scaled_add::emit(out, counted).is_some()
    {
        return;
    }
    if let Some(array_loop) = array_loop(counted, &out.frame.local_arrays) {
        let array = array_loop.array;
        if let ArrayOperation::Fill(value) = array_loop.operation {
            out.push_str("if !TRACE {let limit=");
            emit_expr(out, array_loop.limit);
            write!(
                out,
                ";rt::local_int_fill(&mut v{array},limit,{value}i64);}} else "
            )
            .unwrap();
        } else {
            out.push_str("if TRACE || !{let limit=");
            emit_expr(out, array_loop.limit);
            match array_loop.operation {
                ArrayOperation::Append(value) => write!(
                    out,
                    ";rt::local_int_append(&mut v{array},limit,{value}i64)}} "
                )
                .unwrap(),
                ArrayOperation::AppendRange => {
                    write!(out, ";rt::local_int_append_range(&mut v{array},limit)}} ").unwrap()
                }
                ArrayOperation::Copy(source) => write!(
                    out,
                    ";rt::local_scalar_copy(&mut v{array},&v{source},limit)}} "
                )
                .unwrap(),
                ArrayOperation::ShiftLeft => {
                    write!(out, ";rt::local_scalar_shift_left(&mut v{array},limit)}} ").unwrap()
                }
                ArrayOperation::Fill(_) => unreachable!(),
            }
        }
    }
}

// Allow LLVM to select a value without a branch on an unpredictable condition.
// Restrict speculative evaluation to plain scalar reads and non-trapping arithmetic.
pub(super) fn emit_conditional_write(out: &mut Source, condition: &Expr, body: &[Stmt]) -> bool {
    let Some(Stmt::SetIndex(Expr::Local(slot), key, Expr::BoxValue(value), true, Some(Type::Int))) =
        single_statement(body)
    else {
        return false;
    };
    let plain = |e: &Expr| match e {
        Expr::Int(_) => true,
        Expr::Local(i) => !out.frame.cells.contains(i),
        _ => false,
    };
    if !out.frame.local_arrays.contains_key(slot) || !plain(key) {
        return false;
    }
    let (left, method, right) = match without_site(value) {
        Expr::Add(a, b) => (a, "overflowing_add", b),
        Expr::Sub(a, b) => (a, "overflowing_sub", b),
        Expr::Mul(a, b) => (a, "overflowing_mul", b),
        _ => return false,
    };
    if !plain(left) || !plain(right) {
        return false;
    }
    out.push_str("{let selected=");
    emit_expr(out, condition);
    out.push_str(";if TRACE || !{let candidate=(");
    emit_expr(out, left);
    write!(out, ").{method}(").unwrap();
    emit_expr(out, right);
    write!(out, ");rt::local_int_update(&mut v{slot},").unwrap();
    emit_expr(out, key);
    out.push_str(",selected,candidate)} { if selected {");
    super::emit_statements(out, body);
    out.push_str("}}}\n");
    true
}

pub(super) fn single_statement(body: &[Stmt]) -> Option<&Stmt> {
    let mut statements = body.iter().filter(|stmt| !matches!(stmt, Stmt::Site(_)));
    let stmt = statements.next()?;
    if statements.next().is_some() {
        return None;
    }
    match stmt {
        Stmt::Block(inner) => single_statement(inner),
        _ => Some(stmt),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specializes_only_arrays_with_supported_local_uses() {
        let program = crate::frontend::parse(
            r#"fn run(): int {
                var isolated: array<int> = [];
                push(isolated, 2);
                isolated[0] = 3;
                var aliased: array<int> = [];
                var alias = aliased;
                var captured: array<int> = [];
                fn get(): int { return captured[0]; }
                var reassigned: array<int> = [];
                reassigned = [4];
                return isolated[0];
            }"#,
        )
        .unwrap();
        let function = &program.functions[0];
        let isolated = function
            .body
            .iter()
            .find_map(|statement| match statement {
                Stmt::LetScalarArray(slot, _, _) => Some(*slot),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            analyze(&function.body, &function.cells)
                .into_keys()
                .collect::<Vec<_>>(),
            [isolated]
        );
    }

    #[test]
    fn distinguishes_fixed_resizable_and_shared_float_arrays() {
        let program = crate::frontend::parse(
            r#"fn run(): float {
                var fixed: array<float> = [1.0, 2.0];
                fixed[0] = 3.0;
                var shrinking: array<float> = [2.5];
                var discarded = shrinking.pop();
                var shared: array<float> = [4.0];
                var alias = shared;
                alias[0] = 5.0;
                if (len(fixed) > 0) { return fixed[0] + shared[0]; }
                return 0.0;
            }"#,
        )
        .unwrap();
        let function = &program.functions[0];
        let arrays = analyze(&function.body, &function.cells);
        assert_eq!(
            arrays
                .values()
                .map(|array| (&array.element, array.can_resize))
                .collect::<Vec<_>>(),
            [(&Type::Float, false), (&Type::Float, true)]
        );
    }

    #[test]
    fn bulk_loops_only_hoist_stable_bounds() {
        let program = crate::frontend::parse(
            r#"fn run(): void {
                var source: array<int> = [1, 2, 3];
                var destination: array<int> = [0, 0, 0];
                loop (var i = 0; i < len(source); i = i + 1) { destination[i] = source[i]; }
                loop (var i = 0; i < 1 + 2; i = i + 1) { destination[i] = 4; }
                var growing: array<int> = [1];
                loop (var i = 0; i < len(growing); i = i + 1) { push(growing, 0); }
                loop (var i = 0; i < len(source); i = i + 1) { push(growing, 0); }
                loop (var i = 0; i < len(source); i = i + 1) { push(growing, i); }
                loop (var i = 0; i < len(growing); i = i + 1) { push(growing, i); }
            }"#,
        )
        .unwrap();
        let code = super::super::emit(&program).code;
        assert_eq!(code.matches("rt::local_scalar_copy(").count(), 1);
        assert_eq!(code.matches("rt::local_int_fill(").count(), 1);
        assert_eq!(code.matches("rt::local_int_append(").count(), 1);
        assert_eq!(code.matches("rt::local_int_append_range(").count(), 1);
    }

    #[test]
    fn heap_statistics_in_nested_functions_preserve_array_allocations() {
        let program = crate::frontend::parse(
            r#"fn run(): void {
                var values: array<int> = [];
                push(values, 1);
                fn stats(): void { print(gcStats()); }
                stats();
            }
            run();"#,
        )
        .unwrap();
        assert!(observes_heap(&program));
        assert!(!super::super::emit(&program)
            .code
            .contains("Vec<i64> = vec!"));
    }
}
