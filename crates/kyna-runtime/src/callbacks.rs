thread_local! {
    static CALLBACK_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn native_callback(g: &Globals, f: Value, depth: usize, args: Vec<Value>) -> Value {
    struct Frame;
    impl Drop for Frame {
        fn drop(&mut self) {
            CALLBACK_DEPTH.with(|d| d.set(d.get() - 1));
        }
    }
    if !matches!(f, Value::Closure(_) | Value::Bound(_) | Value::Function(..)) {
        fail("KVM2010", "value is not callable");
    }
    if args.len() != function_arity(&f) {
        fail("KVM2011", "callback argument count mismatch");
    }
    CALLBACK_DEPTH.with(|d| {
        if d.get() >= 64 {
            fail("KVM2004", "maximum native callback depth exceeded");
        }
        d.set(d.get() + 1);
    });
    let _frame = Frame;
    invoke(g, f, depth, args)
}

enum Operation {
    Map,
    Filter,
    Reduce,
    Find,
    Any,
    All,
}
fn callback_loop(
    op: Operation,
    g: &Globals,
    depth: usize,
    a: Array,
    f: Value,
    mut accum: Value,
) -> Value {
    let callback_arity = function_arity(&f);
    match op {
        Operation::Map | Operation::Filter if !matches!(callback_arity, 1 | 2) => {
            fail("KVM2011", "callback argument count mismatch");
        }
        Operation::Reduce if !matches!(callback_arity, 2 | 3) => {
            fail("KVM2011", "callback argument count mismatch");
        }
        _ => {}
    }
    let result = if matches!(op, Operation::Map | Operation::Filter) {
        Some(array(Vec::new()))
    } else {
        None
    };
    let mut i = 0;
    loop {
        let Some(current) = a.0.borrow().get(i).cloned() else {
            break;
        };
        let mut args = Vec::with_capacity(3);
        if matches!(op, Operation::Reduce) {
            args.push(accum.clone());
        }
        args.push(current);
        if callback_arity > args.len() {
            args.push((i as i64).into());
        }
        let out = native_callback(g, f.clone(), depth + 1, args);
        match op {
            Operation::Map => result.as_ref().unwrap().0.borrow_mut().push(out),
            Operation::Reduce => accum = out,
            Operation::Any if out.truthy() => return true.into(),
            Operation::All if !out.truthy() => return false.into(),
            Operation::Filter | Operation::Find => {
                let keep = match op {
                    Operation::Filter => coerce::<bool>(out),
                    _ => out.truthy(),
                };
                if keep {
                    let current = a.0.borrow().get(i).cloned().unwrap_or_else(|| {
                        fail("KRT2104", "callback removed the current collection element")
                    });
                    if matches!(op, Operation::Find) {
                        return current;
                    }
                    result.as_ref().unwrap().0.borrow_mut().push(current);
                }
            }
            _ => {}
        }
        i += 1;
    }
    match op {
        Operation::Map | Operation::Filter => result.unwrap().into(),
        Operation::Reduce => accum,
        Operation::All => true.into(),
        Operation::Any => false.into(),
        Operation::Find => Null.into(),
    }
}
pub fn array_map(g: &Globals, d: usize, a: Array, f: Value) -> Array {
    coerce(callback_loop(Operation::Map, g, d, a, f, Null.into()))
}
pub fn array_filter(g: &Globals, d: usize, a: Array, f: Value) -> Array {
    coerce(callback_loop(Operation::Filter, g, d, a, f, Null.into()))
}
pub fn array_find(g: &Globals, d: usize, a: Array, f: Value) -> Value {
    callback_loop(Operation::Find, g, d, a, f, Null.into())
}
pub fn array_any(g: &Globals, d: usize, a: Array, f: Value) -> bool {
    coerce(callback_loop(Operation::Any, g, d, a, f, Null.into()))
}
pub fn array_all(g: &Globals, d: usize, a: Array, f: Value) -> bool {
    coerce(callback_loop(Operation::All, g, d, a, f, Null.into()))
}
pub fn array_reduce(g: &Globals, d: usize, a: Array, f: Value, z: Value) -> Value {
    callback_loop(Operation::Reduce, g, d, a, f, z)
}
pub fn apply(g: &Globals, d: usize, f: Value, a: Array) -> Value {
    let args = a.0.borrow().clone();
    native_callback(g, f, d + 1, args)
}
pub fn measure(g: &Globals, d: usize, f: Value) -> Float {
    let start = Instant::now();
    native_callback(g, f, d + 1, vec![]);
    Float(start.elapsed().as_secs_f64() * 1e3)
}
pub fn sort_with(g: &Globals, d: usize, a: Array, f: Value) -> Array {
    let mut v = a.0.borrow().clone();
    let comes_before = |left: &Value, right: &Value| {
        native_callback(g, f.clone(), d + 1, vec![left.clone(), right.clone()]).truthy()
    };
    v.sort_by(|left, right| {
        if comes_before(left, right) {
            Ordering::Less
        } else if comes_before(right, left) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    array(v)
}
