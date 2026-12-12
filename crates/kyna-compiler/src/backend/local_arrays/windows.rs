//! Speculative, side-effect-free index ranges for counted loops. A failed
//! arithmetic or slice check must run the original loop from its first iteration.
use super::{without_site, Expr, Source};

pub(super) fn range_excluding(
    key: &Expr,
    counter: usize,
    out: &Source,
    extra: Option<usize>,
) -> Option<String> {
    let index = |expr: &Expr| matches!(without_site(expr), Expr::Local(id) if *id == counter);
    if index(key) {
        return Some("Some(0usize..width)".into());
    }
    let offset = match without_site(key) {
        Expr::Add(a, b) if index(b) => a,
        Expr::Add(a, b) if index(a) => b,
        _ => return None,
    };
    let scalar = |expr: &Expr| match without_site(expr) {
        Expr::Local(id)
            if *id != counter && Some(*id) != extra && !out.frame.cells.contains(id) =>
        {
            Some(format!("v{id}"))
        }
        Expr::Int(n) => Some(format!("{n}i64")),
        _ => None,
    };
    let base = match without_site(offset) {
        Expr::Mul(a, b) => format!("({}).checked_mul({})", scalar(a)?, scalar(b)?),
        other => format!("Some({})", scalar(other)?),
    };
    Some(format!(
        "{base}.and_then(|n|usize::try_from(n).ok()).and_then(|lo|lo.checked_add(width).map(|hi|lo..hi))"
    ))
}
