//! Fold side-effect-free literals before generating Rust.
use super::without_site;
use crate::frontend::{Comparison, Expr};

pub(super) fn fold_literal(expr: &Expr) -> Option<Literal> {
    constant_literal(expr, 8)
}

pub(super) enum Literal {
    Int(i64),
    Bool(bool),
}

impl Literal {
    fn integer(self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(value),
            Self::Bool(_) => None,
        }
    }

    fn boolean(self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(value),
            Self::Int(_) => None,
        }
    }
}

// Bound speculative work on expressions containing a dynamic operand.
fn constant_literal(expr: &Expr, depth: u8) -> Option<Literal> {
    if depth == 0 {
        return None;
    }
    let nested = |expr| constant_literal(expr, depth - 1);
    let expr = without_site(expr);
    let (left, right, evaluate): (_, _, fn(i64, i64) -> Option<i64>) = match expr {
        Expr::Int(value) => return Some(Literal::Int(*value)),
        Expr::Bool(value) => return Some(Literal::Bool(*value)),
        Expr::Not(value) => return Some(Literal::Bool(!nested(value.as_ref())?.boolean()?)),
        Expr::And(left, right) | Expr::Or(left, right) => {
            // Require both operands so feature discovery still visits any
            // calls in a nonliteral short-circuit branch.
            let left = nested(left.as_ref())?.boolean()?;
            let right = nested(right.as_ref())?.boolean()?;
            let value = if matches!(expr, Expr::And(..)) {
                left && right
            } else {
                left || right
            };
            return Some(Literal::Bool(value));
        }
        Expr::Compare(comparison, left, right, _) => {
            let left = nested(left.as_ref())?.integer()?;
            let right = nested(right.as_ref())?.integer()?;
            return Some(Literal::Bool(match comparison {
                Comparison::Eq => left == right,
                Comparison::Ne => left != right,
                Comparison::Lt => left < right,
                Comparison::Le => left <= right,
                Comparison::Gt => left > right,
                Comparison::Ge => left >= right,
            }));
        }
        Expr::Add(left, right) => (left, right, i64::checked_add),
        Expr::Sub(left, right) => (left, right, i64::checked_sub),
        Expr::Mul(left, right) => (left, right, i64::checked_mul),
        Expr::Rem(left, right) => (left, right, |a, b| (b != 0).then(|| a.wrapping_rem(b))),
        _ => return None,
    };
    evaluate(
        nested(left.as_ref())?.integer()?,
        nested(right.as_ref())?.integer()?,
    )
    .map(Literal::Int)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_remainders_fold_with_runtime_semantics() {
        for (dividend, divisor, expected) in [
            (i64::MIN, -1, 0),
            (i64::MIN + 1, 64, -63),
            (i64::MAX, -64, 63),
            (-65, 64, -1),
            (-64, 64, 0),
        ] {
            let expr = Expr::Rem(Box::new(Expr::Int(dividend)), Box::new(Expr::Int(divisor)));
            assert_eq!(
                fold_literal(&expr).and_then(Literal::integer),
                Some(expected)
            );
        }
        let invalid = Expr::Rem(Box::new(Expr::Int(-1)), Box::new(Expr::Int(0)));
        assert!(fold_literal(&invalid).is_none());
    }
}
