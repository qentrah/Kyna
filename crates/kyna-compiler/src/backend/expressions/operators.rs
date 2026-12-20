use super::*;
pub(super) fn emit_fields(out: &mut Source, fields: &[(String, Expr)]) {
    for (name, expr) in fields {
        write!(out, "(rt::Text::from({name:?}),").unwrap();
        emit_expr(out, expr);
        out.push_str("),");
    }
}
pub(super) fn emit_compare(out: &mut Source, comparison: &Comparison, a: &Expr, b: &Expr) {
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

pub(super) fn emit_infix(out: &mut Source, op: &str, a: &Expr, b: &Expr) {
    out.push('(');
    emit_expr(out, a);
    write!(out, " {op} ").unwrap();
    emit_expr(out, b);
    out.push(')');
}

pub(super) fn emit_binary(out: &mut Source, op: &str, a: &Expr, b: &Expr) {
    write!(out, "rt::{op}(").unwrap();
    emit_expr(out, a);
    out.push(',');
    emit_expr(out, b);
    out.push(')');
}
