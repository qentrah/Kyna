fn array_slot(key: &Value, len: usize) -> usize {
    let Value::Int(i) = key else {
        fail(
            "KRT2103",
            &format!("array index must be an integer, got '{}'", key.name()),
        )
    };
    if *i < 0 || *i as u64 >= len as u64 {
        fail(
            "KRT2104",
            &format!("array index {i} is out of bounds for length {len}"),
        )
    }
    *i as usize
}
fn object_key(key: Value) -> Text {
    if let Value::Text(k) = key {
        k
    } else {
        fail(
            "KRT2103",
            &format!("object key must be a string, got '{}'", key.name()),
        )
    }
}
pub fn index(v: Value, k: Value) -> Value {
    match v {
        Value::Array(a) => {
            let vals = a.0.borrow();
            vals[array_slot(&k, vals.len())].clone()
        }
        Value::Object(o) => {
            let k = object_key(k);
            o.0.borrow()
                .get(&k)
                .cloned()
                .unwrap_or_else(|| fail("KRT2105", &format!("object has no field '{k}'")))
        }
        Value::Null(_) => fail("KRT2101", "cannot index null"),
        _ => fail(
            "KRT2102",
            &format!("cannot index value of type '{}'", v.name()),
        ),
    }
}
pub fn member(v: Value, k: &str) -> Value {
    if let Value::Object(o) = v {
        if let Some(v) = o.0.borrow().get(k) {
            return v.clone();
        }
        if let Some(Value::Function(id, arity, call)) = o.1.as_ref().and_then(|c| c.methods.get(k))
        {
            return Value::Bound(o.clone(), *id, *arity, *call);
        }
        fail("KRT2002", &format!("object has no member '{k}'"))
    } else {
        fail(
            "KVM2020",
            &format!("value of type '{}' has no member '{k}'", v.name()),
        )
    }
}
pub fn set_index(v: Value, k: Value, new: Value) {
    match v {
        Value::Array(a) => {
            let mut vals = a.0.borrow_mut();
            let slot = array_slot(&k, vals.len());
            vals[slot] = new;
        }
        Value::Object(o) => {
            let k = object_key(k);
            let mut fields = o.0.borrow_mut();
            *fields.get_mut(&k).unwrap_or_else(|| {
                fail("KRT2105", &format!("unknown field '{k}' on closed object"))
            }) = new;
        }
        _ => fail(
            "KRT2102",
            &format!("cannot assign through value of type '{}'", v.name()),
        ),
    }
}

pub fn value_len(v: Value) -> i64 {
    match v {
        Value::Text(t) => text_len(t),
        Value::Array(a) => a.0.borrow().len() as i64,
        Value::Object(o) => o.0.borrow().len() as i64,
        _ => fail("KSTD2003", "len requires a string, array, or object"),
    }
}
pub fn push(a: Array, v: Value) -> Null {
    a.0.borrow_mut().push(v);
    Null
}
pub fn pop(a: Array) -> Value {
    a.0.borrow_mut().pop().unwrap_or(Value::Null(Null))
}
pub fn keys(o: Object) -> Array {
    array(o.0.borrow().keys().cloned().map(Value::Text).collect())
}
pub fn unique(a: Array) -> Array {
    let mut out = Vec::new();
    for v in a.0.borrow().iter() {
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    array(out)
}
pub fn sorted(a: Array) -> Array {
    let mut v = a.0.borrow().clone();
    v.sort_by(|a, b| match (a, b) {
        (Value::Text(x), Value::Text(y)) => x.cmp(y),
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            a.partial_cmp(b).unwrap_or(Ordering::Equal)
        }
        _ => fail("KCOL1007", "sort supports only numbers or strings"),
    });
    array(v)
}
pub fn create_queue() -> Array {
    array(Vec::new())
}
pub fn dequeue(a: Array) -> Value {
    let mut v = a.0.borrow_mut();
    if v.is_empty() {
        Value::Null(Null)
    } else {
        v.remove(0)
    }
}
pub fn peek_queue(a: Array) -> Value {
    a.0.borrow().first().cloned().unwrap_or(Value::Null(Null))
}
pub fn queue_is_empty(a: Array) -> bool {
    a.0.borrow().is_empty()
}
pub fn text_find(text: Text, needle: Text) -> Value {
    text.find(&*needle)
        .map(|i| Value::Int(text[..i].chars().count() as i64))
        .unwrap_or(Value::Null(Null))
}
pub fn text_split(text: Text, sep: Text) -> Array {
    if sep.is_empty() {
        fail("KTEXT2004", "split separator cannot be empty");
    }
    array(
        text.split(&*sep)
            .map(|part| Value::Text(part.into()))
            .collect(),
    )
}

pub fn set_member(v: Value, k: &str, new: Value) {
    if let Value::Object(o) = v {
        *o.0.borrow_mut()
            .get_mut(k)
            .unwrap_or_else(|| fail("KRT2004", &format!("unknown field '{k}' on closed object"))) =
            new;
    } else {
        fail(
            "KRT2003",
            &format!("member assignment requires an object, got '{}'", v.name()),
        )
    }
}
