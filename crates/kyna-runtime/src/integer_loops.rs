// Bound every intermediate product and prefix, including prefixes that would
// overflow and later cancel. The OR of magnitudes dominates every magnitude.
// Failure leaves all user-visible state untouched for the original checked loop.
#[inline]
fn prefixes_fit(initial: i64, magnitude: u64, scale: u64, count: usize) -> bool {
    let bound = u128::from(magnitude) * u128::from(scale);
    bound.checked_mul(count as u128).is_some_and(|total| {
        total <= (i64::MAX as u64).saturating_sub(initial.unsigned_abs()) as u128
    })
}

#[inline]
pub fn local_int_reduce<const YES: i64, const NO: i64>(
    array: &[i64],
    limit: i64,
    initial: &mut i64,
    choose: impl Fn(i64) -> bool,
) -> bool {
    let Some(data) = usize::try_from(limit).ok().and_then(|n| array.get(..n)) else {
        return false;
    };
    // Sum both the full input and the selected subset so LLVM can use
    // vector comparisons and one mask. Apply the coefficients once at the
    // end. Speculative operations are modulo 2^64 until the proof succeeds.
    let mut magnitude = 0;
    let (mut yes, mut total) = (0i64, 0i64);
    for &value in data {
        magnitude |= value.unsigned_abs();
        total = total.wrapping_add(value);
        if choose(value) {
            yes = yes.wrapping_add(value);
        }
    }
    if !prefixes_fit(
        *initial,
        magnitude,
        YES.unsigned_abs().max(NO.unsigned_abs()),
        data.len(),
    ) {
        return false;
    }
    let no = total.wrapping_sub(yes);
    *initial = initial
        .wrapping_add(yes.wrapping_mul(YES))
        .wrapping_add(no.wrapping_mul(NO));
    true
}

// Keep checked addition in the write loop. A caught overflow must expose
// the last successful accumulator and exactly the writes before the error.
#[inline]
pub fn local_int_prefix(array: &mut [i64], limit: i64, initial: &mut i64) -> bool {
    let Some(data) = usize::try_from(limit).ok().and_then(|n| array.get_mut(..n)) else {
        return false;
    };
    for value in data {
        *initial = add(*initial, *value);
        *value = *initial;
    }
    true
}

// Skip only a proven prefix of misses. Resume at the first possible match
// so the original loop still handles the tail, control flow and index errors.
#[inline]
pub fn local_int_skip_misses(array: &[i64], limit: i64, needle: i64) -> i64 {
    let Some(data) = usize::try_from(limit).ok().and_then(|n| array.get(..n)) else {
        return 0;
    };
    let mut start = 0;
    for block in data.as_chunks::<8>().0 {
        if block.iter().fold(false, |hit, &v| hit | (v == needle)) {
            break;
        }
        start += 8;
    }
    start
}

// Keep the source midpoint and comparison sequence even on unsorted inputs.
// The slice bound ensures lo + hi fits in i64 for every iteration.
#[inline]
pub fn local_int_lower_bound(array: &[i64], low: &mut i64, high: &mut i64, key: i64) -> bool {
    let (Ok(mut lo), Ok(mut hi)) = (usize::try_from(*low), usize::try_from(*high)) else {
        return false;
    };
    if lo > hi || hi > array.len() || *high > i64::MAX / 2 {
        return false;
    }
    while lo < hi {
        let mid = (lo + hi) / 2;
        let advance = array[mid] < key;
        lo = std::hint::select_unpredictable(advance, mid + 1, lo);
        hi = std::hint::select_unpredictable(advance, hi, mid);
    }
    *low = lo as i64;
    *high = hi as i64;
    true
}
