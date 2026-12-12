// Validate the complete span before the first write. On failure the caller
// runs the original checked loop, including any observable partial writes.
#[inline]
pub fn local_int_shift_above(a: &mut [i64], cursor: &mut i64, step: i64, pivot: i64) -> bool {
    let (Ok(mut end), Ok(gap)) = (usize::try_from(*cursor), usize::try_from(step)) else {
        return false;
    };
    if gap == 0 || end >= a.len() {
        return false;
    }
    // Avoid a vector probe when the immediately preceding item already fits.
    if gap == 1 {
        if end == 0 || a[end - 1] <= pivot {
            return true;
        }
        // Only move the suffix strictly greater than the pivot. A binary
        // search here would require sorted input, which is not guaranteed.
        let mut start = end - 1;
        while start >= 8 {
            let block = &a[start - 8..start];
            if block.iter().fold(false, |stop, &x| stop | (x <= pivot)) {
                break;
            }
            start -= 8;
        }
        while start > 0 && a[start - 1] > pivot {
            start -= 1;
        }
        if start < end {
            a.copy_within(start..end, start + 1);
        }
        end = start;
    } else {
        while end >= gap {
            let prev = a[end - gap];
            if prev <= pivot {
                break;
            }
            a[end] = prev;
            end -= gap;
        }
    }
    *cursor = end as i64;
    true
}

#[inline]
pub fn local_int_min_index(a: &[i64], start: i64, end: i64, best: &mut i64) -> bool {
    let (Ok(start), Ok(end), Ok(seed)) = (
        usize::try_from(start),
        usize::try_from(end),
        usize::try_from(*best),
    ) else {
        return false;
    };
    let (Some(values), Some(&initial)) = (a.get(start..end), a.get(seed)) else {
        return false;
    };
    // Keep the current minimum in a register. A tie must retain the earlier index.
    let mut min = initial;
    let (blocks, tail) = values.as_chunks::<8>();
    for (block_idx, block) in blocks.iter().enumerate() {
        if block.iter().fold(false, |found, &x| found | (x < min)) {
            for (offset, &value) in block.iter().enumerate() {
                if value < min {
                    *best = (start + block_idx * 8 + offset) as i64;
                    min = value;
                }
            }
        }
    }
    for (offset, &value) in tail.iter().enumerate() {
        if value < min {
            *best = (end - tail.len() + offset) as i64;
            min = value;
        }
    }
    true
}

#[inline]
pub fn local_int_adjacent_pass(a: &mut [i64], end: i64, changed: &mut bool) -> bool {
    let Some(data) = usize::try_from(end).ok().and_then(|n| a.get_mut(..n)) else {
        return false;
    };
    // The first inverted pair proves that this sweep must swap. Detect it
    // once, outside the carry chain. Ordered inputs need no write at all.
    if !*changed && data.is_sorted() {
        return true;
    }
    if let Some((&first, rest)) = data.split_first() {
        let mut carry = first;

        for i in 0..rest.len() {
            let right = data[i + 1];
            data[i] = carry.min(right);
            carry = carry.max(right);
        }
        data[data.len() - 1] = carry;
        *changed = true;
    }
    true
}

// Expand one run. An invalid range must replay the source loop to expose
// partial writes and the original index error.
#[inline]
pub fn local_int_fill_run(a: &mut [i64], cursor: &mut i64, count: i64, value: i64) -> bool {
    if count <= 0 {
        return true;
    }
    let Some(end) = cursor.checked_add(count) else {
        return false;
    };
    let (Ok(lo), Ok(hi)) = (usize::try_from(*cursor), usize::try_from(end)) else {
        return false;
    };
    let Some(run) = a.get_mut(lo..hi) else {
        return false;
    };
    run.fill(value);
    *cursor = end;
    true
}

// Keep repeated keys in program order. A failing key or addition must
// preserve all earlier increments.
#[inline]
pub fn local_int_histogram(input: &[i64], limit: i64, bins: &mut [i64]) -> bool {
    let Some(keys) = usize::try_from(limit).ok().and_then(|n| input.get(..n)) else {
        return false;
    };
    for &key in keys {
        let count = local_scalar_read(bins, key);
        local_scalar_write(bins, key, add(count, 1));
    }
    true
}
