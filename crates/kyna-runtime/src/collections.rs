fn integer_array_key(key: &Value) -> i64 {
    let Value::Int(i) = key else {
        fail(
            "KRT2103",
            &format!("array index must be an integer, got '{}'", key.name()),
        )
    };
    *i
}
#[inline]
fn checked_array_slot(i: i64, len: usize) -> usize {
    if i < 0 || i as u64 >= len as u64 {
        array_index_out_of_bounds(i, len);
    }
    i as usize
}
#[cold]
fn array_index_out_of_bounds(i: i64, len: usize) -> ! {
    fail("KRT2104", &format!("array index {i} is out of bounds for length {len}"))
}
// Negative and out-of-range indexes map beyond any valid slice on every target.
#[inline]
fn local_array_offset(key: i64) -> usize {
    usize::try_from(key as u64).unwrap_or(usize::MAX)
}

#[inline]
pub fn local_scalar_read<T: Copy>(array: &[T], key: i64) -> T {
    match array.get(local_array_offset(key)) {
        Some(&value) => value,
        None => array_index_out_of_bounds(key, array.len()),
    }
}

#[inline]
pub fn local_scalar_get<T: Copy + Into<Value>>(array: &[T], key: i64) -> Value {
    array
        .get(local_array_offset(key))
        .map(|&value| value.into())
        .unwrap_or(Value::Null(Null))
}

#[inline]
pub fn local_scalar_write<T>(array: &mut [T], key: i64, new: T) {
    let len = array.len();
    match array.get_mut(local_array_offset(key)) {
        Some(value) => *value = new,
        None => array_index_out_of_bounds(key, len),
    }
}

// A skipped update cannot fail. Replay a selected but invalid update in the
// original code to preserve arithmetic-before-bounds error order.
#[inline]
pub fn local_int_update(
    array: &mut [i64],
    key: i64,
    selected: bool,
    (value, overflow): (i64, bool),
) -> bool {
    let Some(slot) = array.get_mut(local_array_offset(key)) else {
        return !selected;
    };
    if selected & overflow {
        return false;
    }
    *slot = std::hint::select_unpredictable(selected, value, *slot);
    true
}

// Leave an invalid span to the original loop so any successful writes
// before the failed iteration are visible to a Kyna error handler.
#[inline]
pub fn local_scalar_copy<T: Copy>(destination: &mut [T], source: &[T], count: i64) -> bool {
    let Ok(count) = usize::try_from(count.max(0)) else { return false };
    match (destination.get_mut(..count), source.get(..count)) {
        (Some(destination), Some(source)) => {
            destination.copy_from_slice(source);
            true
        }
        _ => false,
    }
}

// Move a prefix left by one element. Fall back to the scalar loop when
// its source would go out of bounds after making some of the writes.
#[inline]
pub fn local_scalar_shift_left<T: Copy>(array: &mut [T], count: i64) -> bool {
    if count <= 0 {
        return true;
    }
    let Ok(count) = usize::try_from(count) else { return false };
    if count >= array.len() {
        return false;
    }
    match count {
        1 => array[0] = array[1],
        2 => {
            array[0] = array[1];
            array[1] = array[2];
        }
        3 => {
            array[0] = array[1];
            array[1] = array[2];
            array[2] = array[3];
        }
        _ => array.copy_within(1..=count, 0),
    }
    true
}

#[inline]
pub fn local_int_fill(array: &mut [i64], limit: i64, value: i64) {
    if limit <= 0 {
        return;
    }
    let len = array.len();
    if limit as u64 > len as u64 {
        // A caught bounds error exposes all writes before the failing index.
        array.fill(value);
        array_index_out_of_bounds(len as i64, len);
    }
    array[..limit as usize].fill(value);
}

#[inline]
pub fn local_int_append_range(array: &mut Vec<i64>, count: i64) -> bool {
    if !reserve_ints(array, count) {
        return false;
    }
    array.extend(0..count);
    true
}

#[inline]
pub fn local_int_append(array: &mut Vec<i64>, count: i64, value: i64) -> bool {
    if !reserve_ints(array, count) {
        return false;
    }
    array.resize(array.len() + count.max(0) as usize, value);
    true
}

#[inline]
fn reserve_ints(array: &mut Vec<i64>, count: i64) -> bool {
    if count <= 0 {
        return true;
    }
    let Ok(count) = usize::try_from(count) else {
        return false;
    };
    // Fall back to incremental growth if bulk reservation fails.
    array.try_reserve(count).is_ok()
}

#[inline]
pub fn array_index_value(array: &Array, key: i64) -> Value {
    let values = array.0.borrow();
    values[checked_array_slot(key, values.len())].clone()
}
// Read a scalar payload directly and retain the type check for erased aliases.
macro_rules! array_scalar_read {
    ($method:ident, $ty:ty, $variant:ident, $expected:literal) => {
        #[inline]
        pub fn $method(array: &Array, key: i64) -> $ty {
            let values = array.0.borrow();
            let value = &values[checked_array_slot(key, values.len())];
            if let Value::$variant(value) = value {
                *value
            } else {
                array_element_wrong_type(value, $expected)
            }
        }
    };
}
array_scalar_read!(array_index_int, i64, Int, "int");
array_scalar_read!(array_index_float, Float, Float, "float");

#[cold]
fn array_element_wrong_type(value: &Value, expected: &str) -> ! {
    fail("KRT2200", &format!("expected '{expected}', got '{}'", value.name()))
}
#[inline]
pub fn array_index_write(array: &Array, key: i64, new: Value) {
    let mut values = array.0.borrow_mut();
    let slot = checked_array_slot(key, values.len());
    values[slot] = new;
}
// A typed write can update a matching payload in place. Through a dynamic
// alias a slot can still contain a different variant, which must be dropped.
macro_rules! array_scalar_write {
    ($write:ident, $ty:ty, $variant:ident) => {
        #[inline]
        pub fn $write(array: &Array, key: i64, new: $ty) {
            #[cold]
            #[inline(never)]
            fn replace(slot: &mut Value, new: $ty) {
                *slot = Value::$variant(new);
            }
            let mut values = array.0.borrow_mut();
            let slot = checked_array_slot(key, values.len());
            match &mut values[slot] {
                Value::$variant(value) => *value = new,
                value => replace(value, new),
            }
        }
    };
}
array_scalar_write!(array_index_write_int, i64, Int);
array_scalar_write!(array_index_write_float, Float, Float);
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
        Value::Array(a) => array_index_value(&a, integer_array_key(&k)),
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
pub fn optional_member(v: Value, k: &str) -> Value {
    if let Value::Object(o) = v {
        o.0.borrow().get(k).cloned().unwrap_or(Value::Null(Null))
    } else {
        member(v, k)
    }
}

pub fn member(v: Value, k: &str) -> Value {
    if let Value::Object(o) = v {
        if let Some(v) = o.0.borrow().get(k) {
            return v.clone();
        }
        if let Some(method) = o.1.as_ref().and_then(|c| c.methods.get(k)) {
            return bind_method(o.clone(), method.clone());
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
        Value::Array(a) => array_index_write(&a, integer_array_key(&k), new),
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
#[inline]
pub fn push(a: Array, v: Value) -> Null {
    a.0.borrow_mut().push_back(v);
    Null
}
#[inline]
pub fn pop(a: Array) -> Value {
    a.0.borrow_mut().pop_back().unwrap_or(Value::Null(Null))
}
pub fn keys(o: Object) -> Array {
    array(o.0.borrow().keys().cloned().map(Value::Text).collect())
}
fn unique_keys<'a, K: Copy + Eq + std::hash::Hash>(
    values: &'a VecDeque<Value>,
    key: impl Fn(&'a Value) -> Option<K>,
) -> Option<Vec<Value>> {
    const SMALL: usize = 8;
    let mut items = values.iter();
    let first = items.next()?;
    let mut small = [key(first)?; SMALL];
    let mut out = vec![first.clone()];
    // Repeated runs of the same keys often follow first-seen order.
    let mut next = 1;
    while let Some(value) = items.next() {
        let k = key(value)?;
        if k == small[0] { continue; }
        if k == small[next] {
            next = if next + 1 >= out.len() { 1 } else { next + 1 };
            continue;
        }
        if small[1..out.len()].contains(&k) { continue; }
        if out.len() == SMALL {
            let mut seen = HashSet::with_capacity(values.len().min(4096));
            seen.extend(small);
            seen.insert(k);
            out.push(value.clone());
            for v in items {
                if seen.insert(key(v)?) { out.push(v.clone()); }
            }
            break;
        }
        small[out.len()] = k;
        out.push(value.clone());
    }
    Some(out)
}

pub fn unique(a: Array) -> Array {
    let values = a.0.borrow();
    if values.len() >= 16 {
        let distinct = match values.front() {
            Some(Value::Int(_)) => unique_keys(&values, |v| match v {
                Value::Int(n) => Some(*n),
                _ => None,
            }),
            Some(Value::Text(_)) => unique_keys(&values, |v| match v {
                Value::Text(s) => Some(s.as_ref()),
                _ => None,
            }),
            _ => None,
        };
        if let Some(out) = distinct {
            return array(out);
        }
    }
    // Preserve mixed numeric equality and the identity of reference values.
    let mut out = Vec::new();
    for v in values.iter() {
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    array(out)
}
pub fn sorted(a: Array) -> Array {
    let values = a.0.borrow();
    // Equal integers are indistinguishable. Sorting a compact integer buffer
    // avoids repeatedly comparing and moving boxed values.
    if values.len() >= 32 && values.iter().all(|v| matches!(v, Value::Int(_))) {
        let mut ints: Vec<i64> = values.iter().filter_map(|v| match v {
            Value::Int(n) => Some(*n),
            _ => None,
        }).collect();
        ints.sort_unstable();
        return array(ints.into_iter().map(Value::Int).collect());
    }
    let mut v = a.elements();
    let strings = matches!(v.first(), Some(Value::Text(_)));
    if !v.iter().all(|value| match value {
        Value::Text(_) => strings,
        Value::Int(_) | Value::Float(_) => !strings,
        _ => false,
    }) {
        fail("KCOL1007", "sort supports only numbers or strings");
    }
    v.sort_by(|left, right| match (left, right) {
        (Value::Text(x), Value::Text(y)) => x.cmp(y),
        _ => left.partial_cmp(right).unwrap_or_else(|| {
            let is_nan = |value: &Value| matches!(value, Value::Float(x) if x.0.is_nan());
            is_nan(left).cmp(&is_nan(right))
        }),
    });
    array(v)
}
pub fn create_queue() -> Array {
    array(Vec::new())
}
#[inline]
pub fn dequeue(a: Array) -> Value {
    a.0.borrow_mut().pop_front().unwrap_or(Value::Null(Null))
}
pub fn peek_queue(a: Array) -> Value {
    a.0.borrow().front().cloned().unwrap_or(Value::Null(Null))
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
    let part = |s: &str| Value::Text(s.into());
    if let [byte] = sep.as_bytes() {
        // A one-byte UTF-8 separator is ASCII. Use the character matcher
        // for delimited rows without changing multi-character semantics.
        return array(text.split(char::from(*byte)).map(part).collect());
    }
    array(text.split(&*sep).map(part).collect())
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
pub fn array_slice(a: Array, start: i64, end: i64) -> Array {
    let data = a.0.borrow();
    let len = data.len() as i64;
    let bound = |i: i64| {
        if i < 0 {
            (i + len).max(0) as usize
        } else {
            i.min(len) as usize
        }
    };
    let start = bound(start);
    let end = bound(end).max(start);
    // Bulk-clone contiguous ranges, including ordinary non-queue arrays.
    let (first, _) = data.as_slices();
    if end <= first.len() {
        return array(first[start..end].to_vec());
    }
    array(data.range(start..end).cloned().collect())
}
pub fn array_copy(a: Array) -> Array {
    array_slice(a, 0, i64::MAX)
}
pub fn array_tail(a: Array, start: i64) -> Array {
    array_slice(a, start, i64::MAX)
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
