//! Elide unused data when a fresh result is consumed immediately.
use super::{emit_expr, emit_list, without_site, Expr, Source};
use std::fmt::Write;

// A fresh response cannot be modified before this exact call. Keep the
// original fetch site for transport diagnostics and evaluate the URL once.
pub(super) fn emit_fetch_text(out: &mut Source, callee: &Expr) -> bool {
    let Expr::Member(receiver, key) = without_site(callee) else {
        return false;
    };
    let Expr::At(site, fetch) = receiver.as_ref() else {
        return false;
    };
    let Expr::Builtin(builtin, args) = fetch.as_ref() else {
        return false;
    };
    if key != "text" || builtin.runtime != "service_fetch_url" || args.len() != 1 {
        return false;
    }
    out.services = true;
    out.referenced_sites[*site] = true;
    write!(out, "{{let _operation=TRACE.then(|| rt::operation(SITE{site}));rt::Value::Text(rt::service_fetch_text(").unwrap();
    emit_expr(out, &args[0]);
    out.push_str("))}");
    true
}

pub(super) fn emit_immediate_len(out: &mut Source, args: &[Expr]) -> bool {
    let [Expr::BoxValue(value)] = args else {
        return false;
    };
    // Borrow only for this read. An alias can resize the array between calls.
    if let Expr::Local(slot) = value.as_ref() {
        if out.frame.array_params.contains(slot) {
            write!(out, "rt::array_len(&v{slot})").unwrap();
            return true;
        }
    }
    let Expr::At(site, inner) = value.as_ref() else {
        return false;
    };
    let Expr::Builtin(op, bounds) = inner.as_ref() else {
        return false;
    };
    let helper = match op.runtime {
        "array_slice" => "array_slice_len",
        // Kyna case conversion maps each scalar to exactly one scalar.
        "text_lower" | "text_upper" => "text_len",
        "text_slice" => "text_slice_len",
        "text_tail" => "text_tail_len",
        "text_trim" => "text_trim_len",
        _ => return false,
    };
    out.referenced_sites[*site] = true;
    write!(
        out,
        "{{let _operation=TRACE.then(|| rt::operation(SITE{site}));rt::{helper}("
    )
    .unwrap();
    emit_list(out, bounds);
    out.push_str(")}");
    true
}

#[test]
fn immediate_lengths_do_not_materialize_text() {
    let program = crate::frontend::parse(
        r#"fn sizes(s:str):int { return len(textLower(s))+len(textUpper(s))+len(textTrim(s))+len(textSlice(s,0,1))+len(textSlice(s,-1)); }"#,
    )
    .unwrap();
    let source = crate::backend::emit(&program);
    assert_eq!(source.code.matches("rt::text_len(").count(), 2);
    assert!(source.code.contains("rt::text_trim_len("));
    assert!(source.code.contains("rt::text_slice_len("));
    assert!(source.code.contains("rt::text_tail_len("));
}

#[test]
fn array_parameter_lengths_borrow_the_current_handle() {
    let program =
        crate::frontend::parse("fn size(xs:array<float>):int { return len(xs); }").unwrap();
    let source = crate::backend::emit(&program);
    assert!(source.code.contains("rt::array_len(&v0)"));
}
