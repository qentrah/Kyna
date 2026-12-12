//! Cache only handles in loops that cannot replace a global. Element access
//! still goes through the checked runtime, including writes through aliases.
use super::{Expr, Stmt, Type};
use std::collections::BTreeSet;

pub(super) fn global_array(expr: &Expr) -> Option<usize> {
    if let Expr::UnboxValue(Type::List(_) | Type::Array, value) = expr {
        if let Expr::Global(slot) = **value {
            return Some(slot);
        }
    }
    None
}

#[derive(Default)]
struct Scan(BTreeSet<usize>);

impl Scan {
    fn index(&mut self, array: &Expr, key: &Expr) -> bool {
        if let Some(slot) = global_array(array) {
            self.0.insert(slot);
        }
        self.expr(array) && self.expr(key)
    }

    fn expr(&mut self, e: &Expr) -> bool {
        use Expr::*;
        match e {
            Int(_) | Float(_) | Bool(_) | Global(_) | Local(_) => true,
            At(_, x) | UnboxValue(_, x) | BoxValue(x) | ToFloat(x) | Not(x) => self.expr(x),
            Index(a, k, true) => self.index(a, k),
            Add(a, b)
            | Sub(a, b)
            | Mul(a, b)
            | Rem(a, b)
            | Div(a, b)
            | FloatAdd(a, b)
            | FloatSub(a, b)
            | FloatMul(a, b)
            | Compare(_, a, b, _)
            | And(a, b)
            | Or(a, b) => self.expr(a) && self.expr(b),
            Builtin(op, args) if op.runtime == "value_len" => args.iter().all(|arg| self.expr(arg)),
            // Calls, closures and expression blocks may rebind a global.
            _ => false,
        }
    }

    fn stmt(&mut self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Site(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
            Stmt::Let(_, v) | Stmt::Assign(_, v) => self.expr(v),
            Stmt::SetIndex(a, k, v, true, _) => self.index(a, k) && self.expr(v),
            Stmt::If(test, yes, no) => {
                self.expr(test) && yes.iter().chain(no).all(|s| self.stmt(s))
            }
            Stmt::Block(body) => body.iter().all(|s| self.stmt(s)),
            // Nested loops get their own analysis, with no outer cache.
            _ => false,
        }
    }
}

pub(super) fn stable(
    condition: Option<&Expr>,
    step: Option<&Stmt>,
    body: &[Stmt],
) -> BTreeSet<usize> {
    let mut scan = Scan::default();
    if condition.is_none_or(|e| scan.expr(e))
        && step.is_none_or(|s| scan.stmt(s))
        && body.iter().all(|s| scan.stmt(s))
    {
        scan.0
    } else {
        BTreeSet::new()
    }
}
