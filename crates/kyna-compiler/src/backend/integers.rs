//! Emit checked arithmetic. Successful operations never touch the diagnostic stack.
use super::{emit_expr, Expr, Source};
use crate::frontend::IntegerComparison;
use std::fmt::Write;

pub(super) fn emit_at(out: &mut Source, expr: &Expr, site: usize) -> bool {
    match expr {
        Expr::Add(..) | Expr::Sub(..) | Expr::Mul(..) | Expr::Rem(..) => {
            emit(out, expr, Some(site))
        }
        // Comparisons themselves cannot fail. Operands keep their own locations.
        Expr::Compare(_, _, _, IntegerComparison::BothIntegers) => emit_expr(out, expr),
        _ => return false,
    }
    true
}

pub(super) fn emit(out: &mut Source, expr: &Expr, site: Option<usize>) {
    let (op, left, right) = match expr {
        Expr::Add(a, b) => ("add", a, Some(b)),
        Expr::Sub(a, b) => ("subtract", a, Some(b)),
        Expr::Rem(a, b) => ("remainder", a, Some(b)),
        Expr::Mul(a, b)
            if matches!((a.as_ref(), b.as_ref()),
            (Expr::Local(i), Expr::Local(j)) if i == j) =>
        {
            ("square", a, None)
        }
        Expr::Mul(a, b) if is_successor(a, b) => ("consecutive_product", a, Some(b)),
        Expr::Mul(a, b) => ("multiply", a, Some(b)),
        _ => unreachable!("expected integer arithmetic"),
    };
    write!(out, "rt::{op}{}(", if site.is_some() { "_at" } else { "" }).unwrap();
    emit_expr(out, left);
    if let Some(right) = right {
        out.push(',');
        emit_expr(out, right);
    }
    if let Some(site) = site {
        out.referenced_sites[site] = true;
        write!(out, ",||TRACE.then(||rt::operation(SITE{site}))").unwrap();
    }
    out.push(')');
}

// Match a repeated scalar read with an increment, without changing evaluation
// order or discarding the increment's own checked operation and source site.
fn is_successor(value: &Expr, successor: &Expr) -> bool {
    let Expr::Local(slot) = value else {
        return false;
    };
    let mut successor = successor;
    while let Expr::At(_, inner) = successor {
        successor = inner;
    }
    matches!(successor, Expr::Add(left, right)
        if matches!(left.as_ref(), Expr::Local(other) if slot == other)
            && matches!(right.as_ref(), Expr::Int(1)))
}
