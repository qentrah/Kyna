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
    // Two overlapping stores cover a short run without a scalar tail.
    // Both windows stay within the checked destination.
    match run.len() {
        1 => run[0] = value,
        2..=3 => {
            run[0] = value;
            run[1] = value;
            run[run.len() - 1] = value;
        }
        4..=7 => {
            run.first_chunk_mut::<4>().unwrap().fill(value);
            run.last_chunk_mut::<4>().unwrap().fill(value);
        }
        8..=15 => {
            run.first_chunk_mut::<8>().unwrap().fill(value);
            run.last_chunk_mut::<8>().unwrap().fill(value);
        }
        _ => run.fill(value),
    }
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
    // Coalesce equal keys only when the whole increment fits. Otherwise
    // replay each addition so a caught overflow sees all successful writes.
    let increment = |bins: &mut [i64], key| {
        let count = local_scalar_read(bins, key);
        local_scalar_write(bins, key, add(count, 1));
    };
    // A repeated prefix suggests clustered data. Count the actual runs,
    // including those that cross block boundaries.
    if matches!(keys, [a, b, c, ..] if a == b && b == c) {
        for run in keys.chunk_by(|a, b| a == b) {
            let key = run[0];
            if let Some(next) = local_scalar_read(bins, key).checked_add(run.len() as i64) {
                local_scalar_write(bins, key, next);
            } else {
                for &key in run {
                    increment(bins, key);
                }
            }
        }
        return true;
    }
    let (blocks, tail) = keys.as_chunks::<4>();
    for block in blocks {
        let [a, b, c, d] = *block;
        if (a == b) & (a == c) & (a == d) {
            if let Some(next) = local_scalar_read(bins, a).checked_add(4) {
                local_scalar_write(bins, a, next);
                continue;
            }
        }
        for &key in block {
            increment(bins, key);
        }
    }
    for &key in tail {
        increment(bins, key);
    }
    true
}

// This is one complete pass, starting at the stride. Unlike an isolated
// shift, it establishes sorted prefixes and can search inside them.
#[inline]
pub fn local_int_insertion_pass(a: &mut [i64], limit: i64, step: i64) -> bool {
    let (Ok(n), Ok(gap)) = (usize::try_from(limit), usize::try_from(step)) else {
        return false;
    };
    if gap == 0 || n > a.len() {
        return false;
    }
    let data = &mut a[..n];
    if gap == 1 {
        for i in 1..n {
            let pivot = data[i];
            if data[i - 1] <= pivot {
                continue;
            }
            // Shell passes and nearly sorted arrays usually move only a
            // few entries. Search the prefix only for a long displacement.
            let mut j = i - 1;
            if i >= 16 && data[i - 16] > pivot {
                j = data[..i - 16].partition_point(|&x| x <= pivot);
                data.copy_within(j..i, j + 1);
            } else {
                data[i] = data[j];
                while j > 0 && data[j - 1] > pivot {
                    data[j] = data[j - 1];
                    j -= 1;
                }
            }
            data[j] = pivot;
        }
    } else {
        for i in gap..n {
            let pivot = data[i];
            let mut prev = i - gap;
            if data[prev] <= pivot {
                continue;
            }
            loop {
                data[prev + gap] = data[prev];
                if prev < gap || data[prev - gap] <= pivot {
                    break;
                }
                prev -= gap;
            }
            data[prev] = pivot;
        }
    }
    true
}
