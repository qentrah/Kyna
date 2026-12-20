use kyna_runtime::{
    local_int_lower_bound, local_int_prefix, local_int_reduce, local_int_skip_misses,
};

#[test]
fn all_tails_duplicates_and_subranges_keep_search_semantics() {
    for len in 0..=65 {
        let values: Vec<i64> = (0..len).map(|i| (i * 7) % 19 - 9).collect();
        for key in -10..=10 {
            let first = values
                .iter()
                .position(|&v| v == key)
                .unwrap_or(values.len());
            let skipped = local_int_skip_misses(&values, len, key) as usize;
            assert!(skipped <= first && first - skipped < 8);
            for start in 0..=len {
                // An unsorted input must follow exactly the original probes.
                let (mut left, mut right) = (start, len);
                while left < right {
                    let mid = (left + right) / 2;
                    if values[mid as usize] < key {
                        left = mid + 1;
                    } else {
                        right = mid;
                    }
                }
                let (mut lo, mut hi) = (start, len);
                assert!(local_int_lower_bound(&values, &mut lo, &mut hi, key));
                assert_eq!((lo, hi), (left, right));
            }
        }
        assert_eq!(local_int_skip_misses(&values, len + 1, 20), 0);
    }
}

#[test]
fn reductions_commit_only_when_every_source_operation_fits() {
    let inputs = [i64::MIN, i64::MAX, -123, -1, 0, 1, 19, 100];
    let mut successes = 0;
    for &initial in &inputs {
        for &x in &inputs {
            for &y in &inputs {
                let data = [x, y, 1, -1];
                let expected = data.iter().try_fold(initial, |acc, &v| {
                    if v < 10 {
                        acc.checked_add(v.checked_mul(3)?)
                    } else {
                        acc.checked_sub(v)
                    }
                });
                let mut result = initial;
                if local_int_reduce::<3, -1>(&data, 4, &mut result, |v| v < 10) {
                    assert_eq!(Some(result), expected);
                    successes += 1;
                } else {
                    assert_eq!(result, initial);
                }
            }
        }
    }
    assert!(successes > 100);
    let mut result = i64::MAX;
    assert!(!local_int_reduce::<1, 1>(&[1, -1], 2, &mut result, |_| {
        true
    }));
    assert_eq!(result, i64::MAX);
    let mut data = [10, 20];
    for n in [-1, 3, i64::MAX] {
        assert!(!local_int_prefix(&mut data, n, &mut result));
        assert_eq!(data, [10, 20]);
        assert_eq!(result, i64::MAX);
    }
}
