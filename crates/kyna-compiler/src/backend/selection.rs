//! Select between two small, pure integer assignments without a data-dependent
//! branch. Overflow is observable only on the chosen side of an if statement.
use super::{
    emit_expr, emit_statements, local_arrays::single_statement, without_site, Expr, Source, Stmt,
};
use std::fmt::Write;

fn scalar(e: &Expr, out: &Source) -> Option<String> {
    match without_site(e) {
        Expr::Int(n) => Some(format!("{n}i64")),
        Expr::Local(id) if !out.frame.cells.contains(id) => Some(format!("v{id}")),
        _ => None,
    }
}

fn candidate(body: &[Stmt], out: &Source) -> Option<(usize, String)> {
    let Stmt::Assign(id, expr) = single_statement(body)? else {
        return None;
    };
    let (left, op, right) = match without_site(expr) {
        Expr::Add(a, b) => (a, "overflowing_add", b),
        Expr::Sub(a, b) => (a, "overflowing_sub", b),
        _ => return None,
    };
    let left = scalar(left, out)?;
    let code = match without_site(right) {
        Expr::Mul(a, b) => {
            let (a, b) = (scalar(a, out)?, scalar(b, out)?);
            format!("{{let (p,o)=({a}).overflowing_mul({b});let (v,e)=({left}).{op}(p);(v,o|e)}}")
        }
        _ => format!("({left}).{op}({})", scalar(right, out)?),
    };
    Some((*id, code))
}

pub(super) fn emit(out: &mut Source, condition: &Expr, yes: &[Stmt], no: &[Stmt]) -> Option<()> {
    let (target, a) = candidate(yes, out)?;
    let (other, b) = candidate(no, out)?;
    if target != other || out.frame.cells.contains(&target) {
        return None;
    }
    out.push_str("{let take_first=");
    emit_expr(out, condition);
    // Re-evaluate just the selected arithmetic on error or when tracing. Never
    // duplicate the condition, which may call user code or mutate state.
    write!(out,";let (value,overflow)=std::hint::select_unpredictable(take_first,{a},{b});if TRACE || overflow {{if take_first {{").unwrap();
    emit_statements(out, yes);
    out.push_str("}else{");
    emit_statements(out, no);
    writeln!(out, "}}}}else{{v{target}=value;}}}}").unwrap();
    Some(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_pure_arithmetic_on_the_same_local_is_speculated() {
        let program = crate::frontend::parse(
            r#"fn choose(v: int): int {
            var n = 1;
            var other = 2;
            if (v < 7) { n = n + v * 3; } else { n = n - v; }
            if (v < 7) { n = n + v; } else { other = other - v; }
            if (v < 7) { n = n + argInt(0); } else { n = n - v; }
            if (v < 7) { n = n + v; print(n); } else { n = n - v; }
            return n;
        }"#,
        )
        .unwrap();
        let code = crate::backend::emit(&program).code;
        assert_eq!(code.matches("select_unpredictable(").count(), 1);
    }
}
