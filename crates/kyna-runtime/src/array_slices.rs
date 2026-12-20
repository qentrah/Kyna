fn slice_bounds(len: i64, start: i64, end: i64) -> (usize, usize) {
    let bound = |i: i64| {
        if i < 0 {
            (i + len).max(0) as usize
        } else {
            i.min(len) as usize
        }
    };
    let start = bound(start);
    (start, bound(end).max(start))
}

// Keep the temporary array's allocation and GC scheduling observable without
// cloning elements that cannot escape an immediate length query.
pub fn array_slice_len(a: Array, start: i64, end: i64) -> i64 {
    let (start, end) = slice_bounds(a.0.borrow().len() as i64, start, end);
    drop(array(Vec::new()));
    (end - start) as i64
}

pub fn array_slice(a: Array, start: i64, end: i64) -> Array {
    let data = a.0.borrow();
    let (start, end) = slice_bounds(data.len() as i64, start, end);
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
