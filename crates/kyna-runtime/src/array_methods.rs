pub fn array_push(a: Array, v: Value) -> Array {
    a.0.borrow_mut().push_back(v);
    a
}
pub fn array_last(a: Array) -> Value {
    a.0.borrow().back().cloned().unwrap_or(Value::Null(Null))
}
pub fn array_get(a: Array, i: i64) -> Value {
    usize::try_from(i)
        .ok()
        .and_then(|i| a.0.borrow().get(i).cloned())
        .unwrap_or(Value::Null(Null))
}
pub fn array_set(a: Array, i: i64, v: Value) -> Array {
    let mut data = a.0.borrow_mut();
    let slot = usize::try_from(i)
        .ok()
        .and_then(|i| data.get_mut(i))
        .unwrap_or_else(|| fail("KRT2104", &format!("array index {i} out of bounds")));
    *slot = v;
    drop(data);
    a
}
pub fn array_contains(a: Array, value: Value) -> bool {
    a.0.borrow().contains(&value)
}
pub fn array_index(a: Array, value: Value) -> i64 {
    a.0.borrow()
        .iter()
        .position(|item| item == &value)
        .map_or(-1, |i| i as i64)
}
pub fn array_clear(a: Array) -> Array {
    a.0.borrow_mut().clear();
    a
}
pub fn array_reverse(a: Array) -> Array {
    a.0.borrow_mut().make_contiguous().reverse();
    a
}
pub fn array_join(a: Array, sep: Text) -> Text {
    a.0.borrow()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(&sep)
        .into()
}
pub fn array_join_plain(a: Array) -> Text {
    array_join(a, "".into())
}
pub fn array_concat(args: Vec<Value>) -> Array {
    let mut items = Vec::new();
    for v in args {
        if let Value::Array(a) = v {
            a.append_to(&mut items);
        }
    }
    array(items)
}
