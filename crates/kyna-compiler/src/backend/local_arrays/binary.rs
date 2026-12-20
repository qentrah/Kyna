//! Prove the two bounds move inward before specializing a lower-bound loop.
use super::integer::{invariant, local, read};
use super::{
    emit_expr, single_statement, without_site, Comparison, Expr, IntegerComparison, Source, Stmt,
};
use std::fmt::Write;

pub(super) fn emit(out: &mut Source, block: &[Stmt]) -> Option<()> {
    let [Stmt::Loop {
        condition: Some(test),
        step: None,
        body,
        ..
    }] = block
    else {
        return None;
    };
    let Expr::Compare(Comparison::Lt, a, b, IntegerComparison::BothIntegers) = without_site(test)
    else {
        return None;
    };
    let (Expr::Local(lo), Expr::Local(hi)) = (a.as_ref(), b.as_ref()) else {
        return None;
    };
    if lo == hi || out.frame.cells.contains(lo) || out.frame.cells.contains(hi) {
        return None;
    }
    let mut body = body.iter().filter(|s| !matches!(s, Stmt::Site(_)));
    let (Stmt::Let(mid, expr), Stmt::If(check, yes, no), None) =
        (body.next()?, body.next()?, body.next())
    else {
        return None;
    };
    let Expr::Builtin(div, args) = without_site(expr) else {
        return None;
    };
    let [sum, Expr::Int(2)] = args.as_slice() else {
        return None;
    };
    let Expr::Add(left, right) = without_site(sum) else {
        return None;
    };
    if div.runtime != "int_div" || !local(left, *lo) || !local(right, *hi) {
        return None;
    }
    let Expr::Compare(Comparison::Lt, item, key, IntegerComparison::BothIntegers) =
        without_site(check)
    else {
        return None;
    };
    let array = read(out, item, *mid)?;
    if !invariant(out, key, *mid) || local(key, *lo) || local(key, *hi) {
        return None;
    }
    let (Stmt::Assign(start, next), Stmt::Assign(end, bound)) =
        (single_statement(yes)?, single_statement(no)?)
    else {
        return None;
    };
    let Expr::Add(index, one) = without_site(next) else {
        return None;
    };
    if start != lo
        || end != hi
        || !local(bound, *mid)
        || !local(index, *mid)
        || !matches!(one.as_ref(), Expr::Int(1))
    {
        return None;
    }
    write!(
        out,
        "if TRACE || !rt::local_int_lower_bound(&v{array},&mut v{lo},&mut v{hi},"
    )
    .unwrap();
    emit_expr(out, key);
    out.push_str(") ");
    Some(())
}
