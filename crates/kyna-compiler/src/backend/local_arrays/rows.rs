//! Interleave independent row dot products without reassociating floating-point sums.
use super::{
    emit_expr, float_read, indexed_loop, integer::local, single_statement, windows, without_site,
    Comparison, CountedLoop, Expr, Source, Stmt, Type,
};
use std::fmt::Write;

fn zero(expr: &Expr) -> bool {
    matches!(without_site(expr), Expr::Float(x) if x.to_bits() == 0)
}

fn clamp(stmt: &Stmt, sum: usize) -> bool {
    let Stmt::If(test, yes, no) = stmt else {
        return false;
    };
    let Expr::Compare(Comparison::Lt, a, b, _) = without_site(test) else {
        return false;
    };
    local(a, sum)
        && zero(b)
        && no.is_empty()
        && matches!(single_statement(yes), Some(Stmt::Assign(id, value)) if *id == sum && zero(value))
}

fn store(stmt: &Stmt, row: usize) -> Option<(usize, &Expr)> {
    let stmt = single_statement(std::slice::from_ref(stmt))?;
    let Stmt::SetIndex(Expr::Local(dst), key, Expr::BoxValue(value), true, Some(Type::Float)) =
        stmt
    else {
        return None;
    };
    local(key, row).then_some((*dst, value))
}

// Require exactly matrix[row * width + column]. A shorter stride or a
// displaced start would invalidate the contiguous matrix span.
fn matrix_key(key: &Expr, row: usize, column: usize, width: i64) -> bool {
    let Expr::Add(base, index) = without_site(key) else {
        return false;
    };
    let Expr::Mul(a, b) = without_site(base) else {
        return false;
    };
    let stride = |e| matches!(without_site(e), Expr::Int(n) if *n == width);
    local(index, column) && ((local(a, row) && stride(b)) || (local(b, row) && stride(a)))
}

pub(super) fn emit(out: &mut Source, outer: &CountedLoop<'_>) -> Option<()> {
    let row = outer.counter;
    let mut body = outer.body.iter().filter(|s| !matches!(s, Stmt::Site(_)));
    let (Stmt::Let(sum, initial), Stmt::Block(inner)) = (body.next()?, body.next()?) else {
        return None;
    };
    let (Expr::Int(0), inner) = indexed_loop(inner, out)? else {
        return None;
    };
    let Expr::Int(width @ 1..=4096) = without_site(inner.limit) else {
        return None;
    };
    let Stmt::Assign(target, update) = single_statement(inner.body)? else {
        return None;
    };
    let Expr::FloatAdd(acc, product) = without_site(update) else {
        return None;
    };
    let Expr::FloatMul(left, right) = without_site(product) else {
        return None;
    };
    let (matrix, key) = float_read(left)?;
    let (src, input_key) = float_read(right)?;
    let (bias, bias_key) = float_read(initial)?;
    if target != sum
        || !local(acc, *sum)
        || out.frame.cells.contains(sum)
        || !matrix_key(key, row, inner.counter, *width)
    {
        return None;
    }
    let input = windows::range_excluding(input_key, inner.counter, out, Some(row))?;
    let biases = windows::range_excluding(bias_key, row, out, None)?;
    let next = body.next()?;
    let relu = clamp(next, *sum);
    let (dst, result) = store(if relu { body.next()? } else { next }, row)?;
    let readable = [matrix, bias, src];
    let independent = |slot| {
        !readable.contains(&slot)
            && out
                .frame
                .local_arrays
                .get(&slot)
                .is_some_and(|a| a.element == Type::Float)
    };
    if !local(result, *sum)
        || !independent(dst)
        || !readable
            .iter()
            .all(|id| out.frame.local_arrays.contains_key(id))
    {
        return None;
    }
    let clear = if let Some(stmt) = body.next() {
        let (slot, value) = store(stmt, row)?;
        if slot == dst || !independent(slot) || !zero(value) || body.next().is_some() {
            return None;
        }
        Some(slot)
    } else {
        None
    };
    // Verify every range before the first write. A failed guard or tracing
    // leaves partial progress and error locations to the checked source loop.
    out.push_str("if TRACE || !{let limit=");
    emit_expr(out, outer.limit);
    write!(
        out,
        ";if let Ok(rows)=usize::try_from(limit) {{
        let width=rows; let bias={biases}.and_then(|r|v{bias}.get(r));
        let width={width}usize; let input={input}.and_then(|r|v{src}.get(r));
        let matrix=rows.checked_mul(width).and_then(|n|v{matrix}.get(..n));
        if let (Some(m),Some(x),Some(b),Some(y)"
    )
    .unwrap();
    if clear.is_some() {
        out.push_str(",Some(z)");
    }
    write!(out, ")=(matrix,input,bias,v{dst}.get_mut(..rows)").unwrap();
    if let Some(slot) = clear {
        write!(out, ",v{slot}.get_mut(..rows)").unwrap();
    }
    write!(out, ") {{rt::local_float_rows::<{width},{relu}>(m,x,b,y);").unwrap();
    if clear.is_some() {
        out.push_str("z.fill(rt::Float(0.0));");
    }
    out.push_str("true} else {false}} else {false}} ");
    Some(())
}

#[cfg(test)]
mod tests {
    const EXAMPLE: &str = r#"
        fn layer(base:int):void {
            var w:array<float> = [1.0,2.0,3.0,4.0,5.0,6.0];
            var x:array<float> = [1.0,2.0];
            var y:array<float> = [0.0,0.0];
            var d:array<float> = [1.0,1.0];
            for(var j=0;j<2;j=j+1) {
                var z=w[4+j];
                for(var i=0;i<2;i=i+1) {z=z+w[2*j+i]*x[base+i];}
                if(z<0.0){z=0.0;}
                y[j]=z;
                d[j]=0.0;
            }
            print(y[0]);
        }
        layer(0);
    "#;

    fn optimized(s: &str) -> bool {
        let program = crate::frontend::parse(s).unwrap();
        crate::backend::emit(&program)
            .code
            .contains("rt::local_float_rows")
    }

    #[test]
    fn rows_require_independent_outputs_and_invariant_inputs() {
        assert!(optimized(EXAMPLE));
        assert!(optimized(
            &EXAMPLE
                .replace("d[j]=0.0;", "")
                .replace("if(z<0.0){z=0.0;}", "")
        ));
        for (from, to) in [
            ("2*j", "3*j"),
            ("base+i", "j+i"),
            ("x[base+i]", "y[base+i]"),
            ("d[j]=0.0;", "x[j]=0.0;"),
            ("d[j]=0.0;", "d[j]=1.0;"),
            ("y[j]=z;", "y[j]=z; print(z);"),
            ("z<0.0", "z<=0.0"),
            ("w[4+j]", "w[j+j]"),
            ("z=z+", "z=z-"),
            ("i<2", "i<j"),
        ] {
            assert!(!optimized(&EXAMPLE.replace(from, to)), "{to}");
        }
    }
}
