use super::{Expr, Stmt};

pub(super) fn can_fall_through(body: &[Stmt]) -> bool {
    statements(body).next
}

// Only a comparison of a local binding with null proves anything about a
// subsequent read. A field, global or function call could change in between.
pub(super) fn null_guard(condition: &Expr) -> Option<(usize, bool)> {
    use super::{BinaryOp, Comparison};
    if let Expr::At(_, inner) = condition {
        return null_guard(inner);
    }
    let Expr::DynamicBinary(BinaryOp::Compare(op), a, b) = condition else {
        return None;
    };
    let equal = match op {
        Comparison::Eq => true,
        Comparison::Ne => false,
        _ => return None,
    };
    let (local, null) = match (&**a, &**b) {
        (Expr::Local(slot), Expr::BoxValue(v)) | (Expr::BoxValue(v), Expr::Local(slot)) => {
            (*slot, v)
        }
        _ => return None,
    };
    matches!(**null, Expr::Null).then_some((local, equal))
}

enum Jump {
    Break(usize),
    Continue(usize),
}

/// Exits reachable from a statement or expression. Diverging paths have no exit.
#[derive(Default)]
struct Exits {
    next: bool,
    returns: bool,
    throws: bool,
    jumps: Vec<Jump>,
}

impl Exits {
    fn next() -> Self {
        Self {
            next: true,
            ..Self::default()
        }
    }

    fn join(&mut self, mut other: Self) {
        self.next |= other.next;
        self.returns |= other.returns;
        self.throws |= other.throws;
        self.jumps.append(&mut other.jumps);
    }

    fn then(mut self, continuation: impl FnOnce() -> Self) -> Self {
        if self.next {
            self.next = false;
            self.join(continuation());
        }
        self
    }
}

fn sequence<T>(items: impl IntoIterator<Item = T>, visit: impl Fn(T) -> Exits) -> Exits {
    let mut exits = Exits::next();
    for item in items {
        if !exits.next {
            break;
        }
        exits = exits.then(|| visit(item));
    }
    exits
}

fn statements(body: &[Stmt]) -> Exits {
    sequence(body, statement)
}

fn statement(stmt: &Stmt) -> Exits {
    match stmt {
        Stmt::Block(body) => statements(body),
        Stmt::If(condition, yes, no) => expression(condition).then(|| {
            let mut exits = statements(yes);
            exits.join(statements(no));
            exits
        }),
        Stmt::Loop {
            id,
            condition,
            step,
            body,
        } => {
            let entry = condition.as_ref().map_or_else(Exits::next, expression);
            let mut exits = entry.then(|| {
                let mut iteration = statements(body);
                if let Some(step) = step {
                    iteration.next |= iteration
                        .jumps
                        .iter()
                        .any(|jump| matches!(jump, Jump::Continue(target) if target == id));
                    iteration = iteration.then(|| statement(step));
                }
                // Completing an iteration repeats the loop. A condition
                // can also be false before entering the body.
                iteration.next = condition.is_some();
                iteration
            });
            exits.jumps.retain(|jump| match jump {
                Jump::Break(target) if target == id => {
                    exits.next = true;
                    false
                }
                Jump::Continue(target) if target == id => false,
                _ => true,
            });
            exits
        }
        Stmt::Break(id) => Exits {
            jumps: vec![Jump::Break(*id)],
            ..Exits::default()
        },
        Stmt::Continue(id) => Exits {
            jumps: vec![Jump::Continue(*id)],
            ..Exits::default()
        },
        Stmt::Return(value) => expression(value).then(return_exit),
        Stmt::ReturnVoid => return_exit(),
        Stmt::Throw(value) => expression(value).then(|| Exits {
            throws: true,
            ..Exits::default()
        }),
        Stmt::Try {
            body,
            catch,
            finally,
        } => {
            let mut exits = statements(body);
            if let Some((_, handler)) = catch {
                if exits.throws {
                    exits.throws = false;
                    exits.join(statements(handler));
                }
            }
            // Cleanup runs for any exit from the protected code. Its transfers
            // override the pending exit unless cleanup itself falls through.
            if !finally.is_empty()
                && (exits.next || exits.returns || exits.throws || !exits.jumps.is_empty())
            {
                let mut cleanup = statements(finally);
                if cleanup.next {
                    cleanup.next = false;
                    cleanup.join(exits);
                }
                exits = cleanup;
            }
            exits
        }
        Stmt::Let(_, value)
        | Stmt::Assign(_, value)
        | Stmt::AssignGlobal(_, value)
        | Stmt::DefineGlobal(_, value)
        | Stmt::Eval(value) => expression(value),
        Stmt::SetMember(object, _, value) => sequence([object, value], expression),
        Stmt::SetIndex(object, index, value, ..) => sequence([object, index, value], expression),
        Stmt::Print(values) | Stmt::LetScalarArray(_, _, values) => sequence(values, expression),
        Stmt::Site(_) => Exits::next(),
    }
}

fn return_exit() -> Exits {
    Exits {
        returns: true,
        ..Exits::default()
    }
}

// Value blocks can transfer control from inside an expression. Evaluate
// operands in order, with both paths available at a conditional expression.
fn expression(expr: &Expr) -> Exits {
    use Expr::*;
    let mut exits = match expr {
        Block(body, value) => return statements(body).then(|| expression(value)),
        At(_, value) | BoxValue(value) => return expression(value),
        CheckUnion(_, value)
        | UnboxValue(_, value)
        | Member(value, _)
        | OptionalMember(value, _)
        | Not(value)
        | ToFloat(value)
        | ArgInt(value) => expression(value),
        If(condition, yes, no) => expression(condition).then(|| {
            let mut exits = expression(yes);
            exits.join(expression(no));
            exits
        }),
        And(left, right) | Or(left, right) => expression(left).then(|| {
            let mut exits = expression(right);
            exits.next = true; // Short-circuiting can skip the right operand.
            exits
        }),
        Index(left, right, _)
        | DynamicBinary(_, left, right)
        | Compare(_, left, right, _)
        | Add(left, right)
        | Sub(left, right)
        | Mul(left, right)
        | Div(left, right)
        | Rem(left, right)
        | FloatAdd(left, right)
        | FloatSub(left, right)
        | FloatMul(left, right)
        | Concat(left, right) => sequence([left.as_ref(), right.as_ref()], expression),
        Array(values) | Call(_, values) | Builtin(_, values) => sequence(values, expression),
        Defer(callee, values) | Invoke(callee, values) => {
            expression(callee).then(|| sequence(values, expression))
        }
        Object(fields) | Instance(_, fields, _) => {
            sequence(fields.iter().map(|(_, value)| value), expression)
        }
        Uint(_) | Int(_) | Char(_) | Global(_) | Float(_) | Null | Function(_) | SelfClosure
        | Closure(..) | Bool(_) | Text(_) | Local(_) => Exits::next(),
    };
    // Keep catch paths conservative without trying to prove that an evaluated
    // expression or its runtime operation cannot raise an error.
    exits.throws |= exits.next;
    exits
}
