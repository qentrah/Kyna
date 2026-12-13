//! Scaled vector updates can check both ranges once. Do this only when
//! independent slices, an invariant scalar and a matching destination are proven.
use super::windows::range_excluding;
use super::{
    emit_expr, float_read, single_statement, without_site, CountedLoop, Expr, Source, Stmt, Type,
};
use std::fmt::Write;

struct Update<'a> {
    dst: usize,
    src: usize,
    scale: &'a Expr,
    operation: &'static str,
    destination: String,
    source: String,
}

fn analyze<'a>(
    out: &Source,
    counter: usize,
    binding: Option<(usize, &Expr)>,
    write: &'a Stmt,
) -> Option<Update<'a>> {
    let Stmt::SetIndex(Expr::Local(dst), key, Expr::BoxValue(value), true, Some(Type::Float)) =
        write
    else {
        return None;
    };
    let (previous, product, operation) = match without_site(value) {
        Expr::FloatAdd(a, b) => (a, b, "float_add"),
        Expr::FloatSub(a, b) => (a, b, "float_sub"),
        _ => return None,
    };
    let (read, read_key) = float_read(previous)?;
    let Expr::FloatMul(scale, input) = without_site(product) else {
        return None;
    };
    let (src, source_key) = float_read(input)?;
    let arrays = &out.frame.local_arrays;
    if read != *dst
        || src == *dst
        || arrays.get(dst)?.element != Type::Float
        || arrays.get(&src)?.element != Type::Float
    {
        return None;
    }
    let extra = binding.map(|(slot, _)| slot);
    match without_site(scale) {
        Expr::Float(_) => (),
        Expr::Local(id)
            if *id != counter && Some(*id) != extra && !out.frame.cells.contains(id) => {}
        _ => return None,
    }
    let destination = if let Some((slot, expr)) = binding {
        if out.frame.cells.contains(&slot)
            || ![key, read_key]
                .iter()
                .all(|key| matches!(without_site(key), Expr::Local(id) if *id==slot))
        {
            return None;
        }
        range_excluding(expr, counter, out, extra)?
    } else {
        let range = range_excluding(key, counter, out, None)?;
        if range != range_excluding(read_key, counter, out, None)? {
            return None;
        }
        range
    };
    let source = range_excluding(source_key, counter, out, extra)?;
    Some(Update {
        dst: *dst,
        src,
        scale,
        operation,
        destination,
        source,
    })
}

pub(super) fn emit(out: &mut Source, counted: &CountedLoop<'_>) -> Option<()> {
    let mut body = counted
        .body
        .iter()
        .filter(|s| !matches!(s, Stmt::Site(_)))
        .peekable();
    let binding = if let Some(Stmt::Let(slot, index)) = body.peek().copied() {
        body.next();
        Some((*slot, index))
    } else {
        None
    };
    let mut updates: Vec<Update> = Vec::new();
    let mut clear_input = false;
    let mut reads = std::collections::BTreeSet::new();
    let mut writes = std::collections::BTreeSet::new();
    while let Some(stmt) = body.next() {
        let write = single_statement(std::slice::from_ref(stmt))?;
        // A single update may consume its input. Accept a trailing clear
        // only for exactly the same slice and a positive floating-point zero.
        if let (
            [first],
            Stmt::SetIndex(Expr::Local(slot), key, Expr::BoxValue(value), true, Some(Type::Float)),
        ) = (updates.as_slice(), write)
        {
            if first.src == *slot
                && matches!(without_site(value), Expr::Float(n) if n.to_bits()==0)
                && binding.is_none()
                && body.peek().is_none()
                && range_excluding(key, counted.counter, out, None)? == first.source
            {
                clear_input = true;
                break;
            }
        }
        let next = analyze(out, counted.counter, binding, write)?;
        // Independent updates may run in separate loops only after *every*
        // range has been checked. Never move a read across a write to its array.
        if reads.contains(&next.dst) || writes.contains(&next.src) || !writes.insert(next.dst) {
            return None;
        }
        reads.insert(next.src);
        updates.push(next);
    }
    if updates.is_empty() {
        return None;
    }
    out.push_str("if TRACE || !{let limit=");
    emit_expr(out, counted.limit);
    out.push_str(";if let Ok(width)=usize::try_from(limit) {if let (");
    for i in 0..updates.len() {
        write!(out, "Some(output{i}),Some(input{i}),").unwrap();
    }
    out.push_str(")=(");
    let get = if clear_input { "get_mut" } else { "get" };
    for u in &updates {
        write!(
            out,
            "{}.and_then(|r|v{}.get_mut(r)),{}.and_then(|r|v{}.{get}(r)),",
            u.destination, u.dst, u.source, u.src
        )
        .unwrap();
    }
    out.push_str("){");
    for (i, u) in updates.iter().enumerate() {
        out.push_str("let factor=");
        emit_expr(out, u.scale);
        let op = u.operation;
        if clear_input {
            writeln!(out, ";for (y,x) in output{i}.iter_mut().zip(input{i}) {{*y=rt::{op}(*y,rt::float_mul(factor,*x));*x=rt::Float(0.0);}}").unwrap();
        } else {
            writeln!(out, ";for (y,&x) in output{i}.iter_mut().zip(input{i}) {{*y=rt::{op}(*y,rt::float_mul(factor,x));}}").unwrap();
        }
    }
    out.push_str("true} else {false}} else {false}} ");
    Some(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn clear_must_follow_the_last_use_of_the_same_input_range() {
        let program = crate::frontend::parse(
            r#"
            fn consume(n: int): void {
                var a: array<float> = [1.0, 2.0];
                var b: array<float> = [3.0, 4.0];
                loop (var i = 0; i < n; i = i + 1) {
                    a[i] = a[i] - 2.0 * b[i]; b[i] = 0.0;
                }
                loop (var i = 0; i < n; i = i + 1) {
                    a[i] = a[i] - 2.0 * b[i]; b[i + 1] = 0.0;
                }
                loop (var i = 0; i < n; i = i + 1) {
                    a[i] = a[i] - 2.0 * b[i]; b[i] = 0.0; print(a[i]);
                }
                loop (var i = 0; i < n; i = i + 1) {
                    a[i] = a[i] - 2.0 * b[i]; b[i] = 1.0;
                }
            }
        "#,
        )
        .unwrap();
        let code = crate::backend::emit(&program).code;
        assert_eq!(code.matches("output0.iter_mut().zip(input0)").count(), 1);
        assert!(code.contains("*x=rt::Float(0.0)"));
    }

    #[test]
    fn only_independent_contiguous_updates_use_the_scaled_add_path() {
        let program = crate::frontend::parse(
            r#"
            fn apply(factor: float, start: int, count: int): void {
                var source: array<float> = [1.0, 2.0, 3.0];
                var dest: array<float> = [4.0, 5.0, 6.0];
                loop (var i = 0; i < count; i = i + 1) {
                    const q = start * 2 + i;
                    dest[q] = dest[q] + factor * source[start + i];
                }
                loop (var i = 0; i < len(source); i = i + 1) {
                    dest[i] = dest[i] + 1.5 * source[i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i + 1] + factor * source[i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i] + factor * dest[i + 1];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    const q = start + i;
                    dest[q] = dest[q] + factor * source[q + i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    const unused = argInt(0);
                    dest[i] = dest[i] + factor * source[i];
                }
                var other: array<float> = [0.0, 0.0, 0.0];
                var third: array<float> = [0.0, 0.0, 0.0];
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i] + factor * source[i];
                    other[i] = other[i] + factor * source[i];
                    third[i] = third[i] + factor * dest[i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i] + factor * source[i];
                    other[i] = other[i] + factor * source[i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i] + factor * source[i];
                    other[i] = other[i] + factor * dest[i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i] + factor * source[i];
                    source[i] = source[i] + factor * other[i];
                }
                loop (var i = 0; i < count; i = i + 1) {
                    dest[i] = dest[i] + (factor + 1.0) * source[i];
                }
            }"#,
        )
        .unwrap();
        let code = crate::backend::emit(&program).code;
        assert_eq!(code.matches("output0.iter_mut().zip(input0)").count(), 3);
        assert_eq!(code.matches("output1.iter_mut().zip(input1)").count(), 1);
    }
}
