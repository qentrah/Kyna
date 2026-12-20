fn unique_keys<'a, K: Copy + Eq + std::hash::Hash>(
    values: &'a VecDeque<Value>,
    key: impl Fn(&'a Value) -> Option<K>,
) -> Option<Vec<Value>> {
    const SMALL: usize = 8;
    let mut items = values.iter();
    let first = items.next()?;
    let mut small = [key(first)?; SMALL];
    let mut out = Vec::with_capacity(values.len().min(16));
    out.push(first.clone());
    // Repeated runs of the same keys often follow first-seen order.
    let mut next = 1;
    while let Some(value) = items.next() {
        let k = key(value)?;
        if k == small[0] {
            continue;
        }
        if k == small[next] {
            next = if next + 1 >= out.len() { 1 } else { next + 1 };
            continue;
        }
        if small[1..out.len()].contains(&k) {
            continue;
        }
        if out.len() == SMALL {
            let mut seen = HashSet::with_capacity(values.len().min(4096));
            seen.extend(small);
            seen.insert(k);
            out.push(value.clone());
            // When a batch repeats, compare against the already visited prefix.
            // A mismatch falls back to the set, which holds every distinct key.
            let mut prefix = values.range(..0);
            for v in items {
                let k = key(v)?;
                if prefix.next().and_then(&key) == Some(k) {
                    continue;
                }
                if seen.insert(k) {
                    out.push(v.clone());
                } else if k == small[0] {
                    prefix = values.range(1..);
                }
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
