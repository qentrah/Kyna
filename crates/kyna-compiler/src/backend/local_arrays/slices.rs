//! Local array loops with a nonzero start or a backward stride.
//! Match the operations and slot identities, never the names of user functions.
use super::integer::{indexed_read, invariant, local, read};
use super::{
    emit_expr, single_statement, without_site, Comparison, CountedLoop, Expr, IntegerComparison,
    Source, Stmt, Type,
};
use std::fmt::Write;

fn statements<const N: usize>(body: &[Stmt]) -> Option<[&Stmt; N]> {
    let mut it = body.iter().filter(|s| !matches!(s, Stmt::Site(_)));
    let result = std::array::from_fn(|_| single_statement(std::slice::from_ref(it.next()?)));
    if it.next().is_some() || result.iter().any(Option::is_none) {
        return None;
    }
    Some(result.map(Option::unwrap))
}

fn write_local(stmt: &Stmt, array: usize, from: usize) -> Option<&Expr> {
    let Stmt::SetIndex(Expr::Local(slot), key, Expr::BoxValue(value), true, Some(Type::Int)) = stmt
    else {
        return None;
    };
    (*slot == array && local(value, from)).then_some(key)
}

fn same_step(a: &Expr, b: &Expr) -> bool {
    match (without_site(a), without_site(b)) {
        (Expr::Int(a), Expr::Int(b)) => a == b,
        (Expr::Local(a), Expr::Local(b)) => a == b,
        _ => false,
    }
}

fn previous(key: &Expr, index: usize, gap: &Expr) -> bool {
    matches!(without_site(key), Expr::Sub(a,b) if local(a,index) && same_step(b,gap))
}

struct Shift<'a> {
    array: usize,
    cursor: usize,
    gap: &'a Expr,
    pivot: &'a Expr,
}

// while (j >= gap && a[j-gap] > pivot) { a[j] = a[j-gap]; j = j-gap; }
fn shift_pattern<'a>(out: &Source, statement: &'a Stmt) -> Option<Shift<'a>> {
    let Stmt::Loop {
        condition: Some(test),
        step: None,
        body,
        ..
    } = statement
    else {
        return None;
    };
    let Expr::And(bound, compare) = without_site(test) else {
        return None;
    };
    let Expr::Compare(op, index, step, IntegerComparison::BothIntegers) = without_site(bound)
    else {
        return None;
    };
    let Expr::Local(cursor) = without_site(index) else {
        return None;
    };
    let gap = match (op, without_site(step)) {
        (Comparison::Gt, Expr::Int(0)) => &Expr::Int(1),
        (Comparison::Ge, e) if invariant(out, e, *cursor) => e,
        _ => return None,
    };
    let Expr::Compare(Comparison::Gt, item, pivot, IntegerComparison::BothIntegers) =
        without_site(compare)
    else {
        return None;
    };
    let (array, key) = indexed_read(out, item)?;
    if out.frame.cells.contains(cursor)
        || !invariant(out, pivot, *cursor)
        || !previous(key, *cursor, gap)
    {
        return None;
    }
    let [Stmt::SetIndex(Expr::Local(dst), to, Expr::BoxValue(value), true, Some(Type::Int)), Stmt::Assign(target, next)] =
        statements(body)?
    else {
        return None;
    };
    let (src, from) = indexed_read(out, value)?;
    if *dst != array
        || src != array
        || !local(to, *cursor)
        || !previous(from, *cursor, gap)
        || target != cursor
        || !previous(next, *cursor, gap)
    {
        return None;
    }
    Some(Shift {
        array,
        cursor: *cursor,
        gap,
        pivot,
    })
}

pub(super) fn shift(out: &mut Source, block: &[Stmt]) -> Option<()> {
    let [statement] = block else { return None };
    let Shift {
        array,
        cursor,
        gap,
        pivot,
    } = shift_pattern(out, statement)?;
    write!(
        out,
        "if TRACE || !rt::local_int_shift_above(&mut v{array},&mut v{cursor},"
    )
    .unwrap();
    emit_expr(out, gap);
    out.push(',');
    emit_expr(out, pivot);
    out.push_str(") ");
    Some(())
}

// The outer loop establishes a sorted prefix in each stride. Both
// temporaries must be private and the pivot must be restored at the cursor.
fn insertion(out: &mut Source, init: &Expr, counted: &CountedLoop<'_>) -> Option<()> {
    let [Stmt::Let(value, item), Stmt::Let(j, start), shift, restore] = statements(counted.body)?
    else {
        return None;
    };
    let Shift {
        array,
        cursor,
        gap,
        pivot,
    } = shift_pattern(out, shift)?;
    if cursor != *j
        || !local(start, counted.counter)
        || !local(pivot, *value)
        || !same_step(init, gap)
        || read(out, item, counted.counter)? != array
        || !local(write_local(restore, array, *value)?, cursor)
    {
        return None;
    }
    out.push_str("if TRACE || !{let limit=");
    emit_expr(out, counted.limit);
    write!(out, ";rt::local_int_insertion_pass(&mut v{array},limit,").unwrap();
    emit_expr(out, gap);
    out.push_str(")} ");
    Some(())
}

pub(super) fn indexed(out: &mut Source, init: &Expr, loop_: &CountedLoop<'_>) -> Option<()> {
    if insertion(out, init, loop_).is_some()
        || matches!(init, Expr::Int(1)) && adjacent(out, loop_).is_some()
    {
        return Some(());
    }
    let i = loop_.counter;
    let Stmt::If(test, yes, no) = single_statement(loop_.body)? else {
        return None;
    };
    let Stmt::Assign(best, index) = single_statement(yes)? else {
        return None;
    };
    if !no.is_empty()
        || *best == i
        || !local(index, i)
        || local(loop_.limit, *best)
        || out.frame.cells.contains(best)
    {
        return None;
    }
    let Expr::Compare(Comparison::Lt, left, right, IntegerComparison::BothIntegers) =
        without_site(test)
    else {
        return None;
    };
    let array = read(out, left, i)?;
    if read(out, right, *best)? != array {
        return None;
    }
    // A checked start is evaluated once on success. Repeating its pure
    // operands on a failed span guard cannot call user code.
    if !invariant(out, init, i)
        && !matches!(without_site(init),Expr::Add(a,b) if invariant(out,a,i) && invariant(out,b,i))
    {
        return None;
    }
    write!(out, "if TRACE || !rt::local_int_min_index(&v{array},").unwrap();
    emit_expr(out, init);
    out.push(',');
    emit_expr(out, loop_.limit);
    write!(out, ",&mut v{best}) ").unwrap();
    Some(())
}

// One adjacent compare/exchange sweep. The flag can already be true.
fn adjacent(out: &mut Source, loop_: &CountedLoop<'_>) -> Option<()> {
    let [Stmt::Let(left, x), Stmt::Let(right, y), Stmt::If(test, yes, no)] =
        statements(loop_.body)?
    else {
        return None;
    };
    let i = loop_.counter;
    let (array, key) = indexed_read(out, x)?;
    let one = Expr::Int(1);
    if !previous(key, i, &one) || read(out, y, i)? != array || !no.is_empty() {
        return None;
    }
    let Expr::Compare(Comparison::Gt, a, b, IntegerComparison::BothIntegers) = without_site(test)
    else {
        return None;
    };
    let [first, second, Stmt::Assign(flag, Expr::Bool(true))] = statements(yes)? else {
        return None;
    };
    if !local(a, *left)
        || !local(b, *right)
        || out.frame.cells.contains(flag)
        || !previous(write_local(first, array, *right)?, i, &one)
        || !local(write_local(second, array, *left)?, i)
    {
        return None;
    }
    out.push_str("if TRACE || !{let end=");
    emit_expr(out, loop_.limit);
    write!(
        out,
        ";rt::local_int_adjacent_pass(&mut v{array},end,&mut v{flag})}} "
    )
    .unwrap();
    Some(())
}

// for (var i=0; i<counts[key]; i=i+1) { output[pos]=key; pos=pos+1; }
// Read counts[key] only once, after proving both are invariant in the body.
pub(super) fn fill_run(out: &mut Source, block: &[Stmt]) -> Option<()> {
    let [Stmt::Let(counter, Expr::Int(0)), Stmt::Loop {
        condition: Some(condition),
        step: Some(step),
        body,
        ..
    }] = block
    else {
        return None;
    };
    let Expr::Compare(Comparison::Lt, index, count, IntegerComparison::BothIntegers) =
        without_site(condition)
    else {
        return None;
    };
    let (source, key) = indexed_read(out, count)?;
    let Expr::Local(k) = without_site(key) else {
        return None;
    };
    let [write, Stmt::Assign(cursor, advance)] = statements(body)? else {
        return None;
    };
    let Stmt::SetIndex(Expr::Local(dst), ..) = write else {
        return None;
    };
    let Stmt::Assign(target, next) = step.as_ref() else {
        return None;
    };
    let increment = |e: &Expr, slot| matches!(without_site(e),Expr::Add(a,b) if local(a,slot) && matches!(b.as_ref(),Expr::Int(1)));
    if source == *dst
        || out.frame.local_arrays.get(dst)?.element != Type::Int
        || *cursor == *counter
        || *k == *cursor
        || *k == *counter
        || out.frame.cells.contains(counter)
        || out.frame.cells.contains(cursor)
        || out.frame.cells.contains(k)
        || !local(index, *counter)
        || target != counter
        || !increment(next, *counter)
        || !local(write_local(write, *dst, *k)?, *cursor)
        || !increment(advance, *cursor)
    {
        return None;
    }
    out.push_str("if TRACE || !{let count=");
    emit_expr(out, count);
    write!(
        out,
        ";rt::local_int_fill_run(&mut v{dst},&mut v{cursor},count,v{k})}} "
    )
    .unwrap();
    Some(())
}

pub(super) fn histogram(out: &mut Source, counted: &CountedLoop<'_>) -> Option<()> {
    let [Stmt::Let(key, item), Stmt::SetIndex(Expr::Local(bins), index, Expr::BoxValue(value), true, Some(Type::Int))] =
        statements(counted.body)?
    else {
        return None;
    };
    let input = read(out, item, counted.counter)?;
    let Expr::Add(count, one) = without_site(value) else {
        return None;
    };
    if input == *bins
        || !local(index, *key)
        || read(out, count, *key)? != *bins
        || !matches!(one.as_ref(), Expr::Int(1))
    {
        return None;
    }
    out.push_str("if TRACE || !{let limit=");
    emit_expr(out, counted.limit);
    write!(
        out,
        ";rt::local_int_histogram(&v{input},limit,&mut v{bins})}} "
    )
    .unwrap();
    Some(())
}

#[cfg(test)]
mod tests {
    fn emit(body: &str) -> String {
        let program = crate::frontend::parse(&format!(
            "fn run(n:int):void {{
            var a: array<int> = [3,2,1];
            var b: array<int> = [0,0,0];
            var j=2;
            var changed=false;
            const k=1;
            {body}
        }} run(3);"
        ))
        .unwrap();
        crate::backend::emit(&program).code
    }

    #[test]
    fn specialize_only_exact_side_effects_and_invariant_operands() {
        let cases = [
            ("insertion_pass", "for(var i=k;i<n;i=i+1){const v=a[i]; var p=i; while(p>=k && a[p-k]>v){a[p]=a[p-k];p=p-k;} a[p]=v;}",
             [("i=k","i=0"),("a[p]=v","a[i]=v"),("var p=i","var p=j")]),
            ("insertion_pass", "for(var i=1;i<n;i=i+1){const v=a[i]; var p=i; while(p>0 && a[p-1]>v){a[p]=a[p-1];p=p-1;} a[p]=v;}",
             [("v=a[i]","v=b[i]"),(">v",">=v"),("a[p]=v;","a[p]=v; print(p);")]),
            ("shift_above", "while(j>0 && a[j-1]>k) {a[j]=a[j-1]; j=j-1;}",
             [(">k",">j"),("=a[j-1]","=b[j-1]"),("j=j-1","j=j-2")]),
            ("min_index", "for(var i=1;i<n;i=i+1){if(a[i]<a[j]){j=i;}}",
             [("i<n","i<j"),("<a[j]","<=a[j]"),("j=i;","j=i; print(j);")]),
            ("adjacent_pass","for(var i=1;i<n;i=i+1){const x=a[i-1];const y=a[i];if(x>y){a[i-1]=y;a[i]=x;changed=true;}}",
             [("x>y","x>=y"),("a[i]=x","a[i]=y"),("changed=true","changed=false")]),
            ("fill_run", "for(var i=0;i<b[k];i=i+1){a[j]=k;j=j+1;}",
             [("i<b[k]","i<b[j]"),("a[j]=k","b[j]=k"),("j=j+1","j=j+2")]),
            ("histogram","for(var i=0;i<n;i=i+1){const x=a[i];b[x]=b[x]+1;}",
             [("x=a[i]","x=b[i]"),("b[x]=","b[j]="),("b[x]+1","b[x]+2")]),
        ];
        for (name, body, mutations) in cases {
            let call = format!("rt::local_int_{name}(");
            assert!(emit(body).contains(&call), "{name}");
            for (from, to) in mutations {
                let altered = body.replace(from, to);
                assert!(!emit(&altered).contains(&call), "{name}: {altered}");
            }
        }
    }
}
