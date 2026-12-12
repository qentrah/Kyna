//! Hoist bounds checks for contiguous floating-point dot products.
//! Preserve the original accumulator and the order of every multiply and add.
use super::{emit_expr, windows, without_site, CountedLoop, Expr, Source, Stmt, Type};
use std::fmt::Write;

fn slice(expr: &Expr, counter: usize, out: &Source) -> Option<String> {
    let (slot, key) = super::float_read(expr)?;
    if out.frame.local_arrays.get(&slot)?.element != Type::Float {
        return None;
    }
    let range = windows::range_excluding(key, counter, out, None)?;
    Some(format!("{range}.and_then(|r|v{slot}.get(r))"))
}

// The caller emits the original block after this guard, including all source sites.
pub(super) fn emit(out: &mut Source, counted: &CountedLoop<'_>) -> Option<()> {
    let Stmt::Assign(target, value) = super::single_statement(counted.body)? else {
        return None;
    };
    if out.frame.cells.contains(target) {
        return None;
    }
    let Expr::FloatAdd(acc, product) = without_site(value) else {
        return None;
    };
    if !matches!(without_site(acc), Expr::Local(id) if id == target) {
        return None;
    }
    let Expr::FloatMul(left, right) = without_site(product) else {
        return None;
    };
    let left = slice(left, counted.counter, out)?;
    let right = slice(right, counted.counter, out)?;
    out.push_str("if TRACE || !{let limit=");
    emit_expr(out, counted.limit);
    write!(out, ";if let Ok(width)=usize::try_from(limit) {{
        if let (Some(lhs),Some(rhs))=({left},{right}) {{
            for (&x,&y) in lhs.iter().zip(rhs) {{v{target}=rt::float_add(v{target},rt::float_mul(x,y));}}
            true
        }} else {{false}}
    }} else {{false}}}} ").unwrap();
    Some(())
}

#[cfg(test)]
mod tests {
    fn emitted(body: &str) -> String {
        let text = format!(
            "fn sum(row: int): float {{
            var a: array<float> = [1.0, 2.0, 3.0, 4.0];
            var b: array<float> = [2.0, 5.0];
            var acc = 0.0;
            {body}
            return acc;
        }} print(sum(1));"
        );
        let program = crate::frontend::parse(&text).unwrap();
        crate::backend::emit(&program).code
    }

    #[test]
    fn hoists_only_pure_contiguous_float_reads() {
        let code = emitted(
            "loop (var i = 0; i < len(b); i = i + 1) { acc = acc + a[2 * row + i] * b[i]; }",
        );
        assert!(code.contains("lhs.iter().zip(rhs)"), "{code}");
        assert!(code.contains("rt::local_scalar_read"));
        for body in [
            "loop (var i = 0; i < 2; i = i + 1) { acc = acc + a[i + i] * b[i]; }",
            "loop (var i = 0; i < 2; i = i + 1) { acc = acc + a[i * row + i] * b[i]; }",
            "loop (var i = 0; i < 2; i = i + 1) { acc = acc + a[i] * b[i]; print(acc); }",
            "loop (var i = 0; i < 2; i = i + 1) { acc = acc + a[argInt(0) + i] * b[i]; }",
            "var other = a; loop (var i = 0; i < 2; i = i + 1) { acc = acc + a[i] * b[i]; }",
        ] {
            assert!(!emitted(body).contains("lhs.iter().zip(rhs)"), "{body}");
        }
    }
}
