//! Recognize pure integer scans over non-escaping local arrays.
use super::{
    emit_expr, single_statement, without_site, Comparison, CountedLoop, Expr, IntegerComparison,
    Source, Stmt, Type,
};
use std::fmt::Write;

pub(super) fn local(e: &Expr, slot: usize) -> bool {
    matches!(without_site(e), Expr::Local(i) if *i == slot)
}

pub(super) fn read(out: &Source, e: &Expr, index: usize) -> Option<usize> {
    let (slot, key) = indexed_read(out, e)?;
    local(key, index).then_some(slot)
}

pub(super) fn indexed_read<'a>(out: &Source, e: &'a Expr) -> Option<(usize, &'a Expr)> {
    let Expr::UnboxValue(Type::Int, expr) = without_site(e) else {
        return None;
    };
    let Expr::Index(array, key, true) = without_site(expr) else {
        return None;
    };
    let Expr::Local(slot) = array.as_ref() else {
        return None;
    };
    (out.frame.local_arrays.get(slot)?.element == Type::Int).then_some((*slot, key))
}

pub(super) fn invariant(out: &Source, expr: &Expr, counter: usize) -> bool {
    match without_site(expr) {
        Expr::Local(i) => *i != counter && !out.frame.cells.contains(i),
        Expr::Int(_) => true,
        _ => false,
    }
}

pub(super) fn search(out: &mut Source, counted: &CountedLoop<'_>) -> Option<()> {
    let Stmt::If(test, _, no) = single_statement(counted.body)? else {
        return None;
    };
    let Expr::Compare(Comparison::Eq, a, b, IntegerComparison::BothIntegers) = without_site(test)
    else {
        return None;
    };
    let counter = counted.counter;
    if !no.is_empty() || !invariant(out, b, counter) {
        return None;
    }
    let array = read(out, a, counter)?;
    write!(
        out,
        "{{let mut v{counter}=if TRACE {{0i64}} else {{rt::local_int_skip_misses(&v{array},"
    )
    .unwrap();
    emit_expr(out, counted.limit);
    out.push(',');
    emit_expr(out, b);
    out.push_str(")};\n");
    Some(())
}

// Recognize acc += x * constant and acc -= x * constant. The runtime checks
// the absolute coefficient bound before exposing the speculative result.
fn term(body: &[Stmt], value: usize) -> Option<(usize, i64)> {
    let Stmt::Assign(dst, expr) = single_statement(body)? else {
        return None;
    };
    let (lhs, rhs, sign) = match without_site(expr) {
        Expr::Add(a, b) => (a, b, 1i64),
        Expr::Sub(a, b) => (a, b, -1i64),
        _ => return None,
    };
    if !local(lhs, *dst) {
        return None;
    }
    let scale = match without_site(rhs) {
        Expr::Mul(a, b) if local(a, value) => {
            let Expr::Int(n) = without_site(b) else {
                return None;
            };
            *n
        }
        e if local(e, value) => 1,
        _ => return None,
    };
    Some((*dst, sign.checked_mul(scale)?))
}

pub(super) fn reduction(out: &mut Source, counted: &CountedLoop<'_>) -> Option<()> {
    let mut body = counted.body.iter().filter(|s| !matches!(s, Stmt::Site(_)));
    let first = single_statement(std::slice::from_ref(body.next()?))?;
    let second = body
        .next()
        .and_then(|s| single_statement(std::slice::from_ref(s)));
    if body.next().is_some() {
        return None;
    }
    let counter = counted.counter;
    let stable = |target: usize| {
        target != counter && !out.frame.cells.contains(&target) && !local(counted.limit, target)
    };
    match first {
        Stmt::Let(value, expr) => {
            let array = read(out, expr, counter)?;
            let Stmt::If(test, yes, no) = second? else {
                return None;
            };
            let Expr::Compare(_, a, b, IntegerComparison::BothIntegers) = without_site(test) else {
                return None;
            };
            let (target, y) = term(yes, *value)?;
            let (other, n) = term(no, *value)?;
            if !stable(target)
                || target != other
                || target == *value
                || !local(a, *value)
                || !invariant(out, b, counter)
                || local(b, target)
                || out.frame.cells.contains(value)
            {
                return None;
            }
            write!(
                out,
                "if TRACE || !rt::local_int_reduce::<{{{y}i64}},{{{n}i64}}>(&v{array},"
            )
            .unwrap();
            emit_expr(out, counted.limit);
            write!(out, ",&mut v{target},|v{value}|").unwrap();
            emit_expr(out, without_site(test));
            out.push_str(") ");
        }
        Stmt::Assign(target, expr) if stable(*target) => {
            let Expr::Add(lhs, rhs) = without_site(expr) else {
                return None;
            };
            if !local(lhs, *target) {
                return None;
            }
            let array = read(out, rhs, counter)?;
            if let Some(Stmt::SetIndex(
                Expr::Local(dst),
                key,
                Expr::BoxValue(item),
                true,
                Some(Type::Int),
            )) = second
            {
                if *dst != array || !local(key, counter) || !local(item, *target) {
                    return None;
                }
                out.push_str("if TRACE || !{let limit=");
                emit_expr(out, counted.limit);
                write!(
                    out,
                    ";rt::local_int_prefix(&mut v{array},limit,&mut v{target})}} "
                )
                .unwrap();
            } else if single_statement(counted.body).is_some() {
                write!(out, "if TRACE || !rt::local_int_reduce::<1,1>(&v{array},").unwrap();
                emit_expr(out, counted.limit);
                write!(out, ",&mut v{target},|_|true) ").unwrap();
            } else {
                return None;
            }
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    fn emitted(body: &str) -> String {
        let src = format!(
            "fn run(n: int, key: int): int {{
            var a: array<int> = [7, 8, 9];
            var sum = 0;
            {body}
            return sum;
        }} print(run(3, 9));"
        );
        let program = crate::frontend::parse(&src).unwrap();
        crate::backend::emit(&program).code
    }

    #[test]
    fn requires_stable_bounds_and_pure_conditions() {
        let counted = |body: &str| emitted(&format!("for (var i=0; i<n; i=i+1) {{ {body} }}"));
        assert!(counted("sum = sum + a[i];").contains("rt::local_int_reduce"));
        assert!(counted("sum = sum + a[i]; a[i] = sum;").contains("rt::local_int_prefix"));
        assert!(
            counted("if (a[i] == key) { sum = i; break; }").contains("rt::local_int_skip_misses")
        );
        assert!(
            counted("const v=a[i]; if (v<key) { sum=sum+v*5; } else { sum=sum-v; }")
                .contains("rt::local_int_reduce")
        );
        for body in [
            "const v=a[i]; if (v<sum) { sum=sum+v; } else { sum=sum-v; }",
            "const v=a[i]; if (v<i) { sum=sum+v; } else { sum=sum-v; }",
            "sum=sum+a[i]; print(sum);",
            "sum=sum+a[i]; a[0]=sum;",
            "if (a[i]==i) { break; }",
            "if (a[i]==argInt(0)) { break; }",
            "if (a[i]==key) { break; } else { sum=sum+1; }",
        ] {
            assert!(!counted(body).contains("rt::local_int_"), "{body}");
        }
        for body in [
            "var other = a; for(var i=0;i<n;i=i+1) {sum=sum+a[i];}",
            "for(var i=0;i<sum;i=i+1) {sum=sum+a[i];}",
            "fn get():int{return sum;} for(var i=0;i<n;i=i+1) {sum=sum+a[i];}",
        ] {
            assert!(!emitted(body).contains("rt::local_int_reduce"), "{body}");
        }
    }

    #[test]
    fn accepts_only_the_original_lower_bound_recurrence() {
        let source = "var lo=0; var hi=n; while(lo<hi) { const m=intDiv(lo+hi,2); if(a[m]<key){lo=m+1;}else{hi=m;} }";
        assert!(emitted(source).contains("rt::local_int_lower_bound"));
        for (from, to) in [
            ("<key", "<lo"),
            ("<key", "<hi"),
            ("<key", "<m"),
            ("m+1", "m+2"),
            ("hi=m;", "hi=m; print(m);"),
            ("hi,2", "hi,3"),
        ] {
            assert!(!emitted(&source.replace(from, to)).contains("rt::local_int_lower_bound"));
        }
    }
}
