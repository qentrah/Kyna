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
        let out = invoke(g, f.clone(), depth + 1, args);
        match op {
            Operation::Map => result.as_ref().unwrap().0.borrow_mut().push(out),
            Operation::Reduce => accum = out,
            Operation::Any if out.truthy() => return true.into(),
            Operation::All if !out.truthy() => return false.into(),
            Operation::Filter | Operation::Find if out.truthy() => {
                let current = a.0.borrow().get(i).cloned().unwrap_or_else(|| {
                    fail("KRT2104", "callback removed the current collection element")
                });
                if matches!(op, Operation::Find) {
                    return current;
                }
                result.as_ref().unwrap().0.borrow_mut().push(current);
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
    invoke(g, f, d + 1, args)
}
pub fn measure(g: &Globals, d: usize, f: Value) -> Float {
    let start = Instant::now();
    invoke(g, f, d + 1, vec![]);
    Float(start.elapsed().as_secs_f64() * 1e3)
}
pub fn sort_with(g: &Globals, d: usize, a: Array, f: Value) -> Array {
    let mut v = a.0.borrow().clone();
    v.sort_by(|x, y| {
        if invoke(g, f.clone(), d + 1, vec![y.clone(), x.clone()]).truthy() {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    });
    array(v)
}
