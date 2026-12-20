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

pub(super) fn emit_slice_len(out: &mut Source, args: &[Expr]) -> bool {
    let [Expr::BoxValue(value)] = args else {
        return false;
    };
    let Expr::At(site, inner) = value.as_ref() else {
        return false;
    };
    let Expr::Builtin(op, bounds) = inner.as_ref() else {
        return false;
    };
    if op.runtime != "array_slice" {
        return false;
    }
    out.referenced_sites[*site] = true;
    write!(
        out,
        "{{let _operation=TRACE.then(|| rt::operation(SITE{site}));rt::array_slice_len("
    )
    .unwrap();
    emit_list(out, bounds);
    out.push_str(")}");
    true
}
