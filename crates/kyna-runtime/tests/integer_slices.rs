use kyna_runtime::{
    local_int_adjacent_pass, local_int_fill_run, local_int_insertion_pass, local_int_min_index,
    local_int_shift_above,
};

#[test]
fn slice_operations_match_source_order_and_ties() {
    for n in 0..=65 {
        let mixed: Vec<i64> = (0..n).map(|i| (i * 17 + n) % 23 - 11).collect();
        let mut ordered = mixed.clone();
        ordered.sort_unstable();
        let mut reversed = ordered.clone();
        reversed.reverse();
        for input in [mixed, ordered, reversed, vec![7; n as usize]] {
            for initial in [false, true] {
                let mut expected = input.clone();
                let mut changed = initial;
                for i in 1..input.len() {
                    if expected[i - 1] > expected[i] {
                        expected.swap(i - 1, i);
                        changed = true;
                    }
                }
                let mut actual = input.clone();
                let mut flag = initial;
                assert!(local_int_adjacent_pass(&mut actual, n, &mut flag));
                assert_eq!((actual, flag), (expected, changed));
            }
            for end in 0..input.len() {
                for gap in [1, 2, 3, 7, 16, 65] {
                    for pivot in [i64::MIN, -1, 7, i64::MAX] {
                        let mut expected = input.clone();
                        let mut j = end;
                        while j >= gap && expected[j - gap] > pivot {
                            expected[j] = expected[j - gap];
                            j -= gap;
                        }
                        let mut actual = input.clone();
                        let mut cursor = end as i64;
                        assert!(local_int_shift_above(
                            &mut actual,
                            &mut cursor,
                            gap as i64,
                            pivot
                        ));
                        assert_eq!((actual, cursor), (expected, j as i64));
                    }
                }
                let mut best = (n - 1) as usize;
                for i in 0..end {
                    if input[i] < input[best] {
                        best = i;
                    }
                }
                let mut actual = n - 1;
                assert!(local_int_min_index(&input, 0, end as i64, &mut actual));
                assert_eq!(actual, best as i64);
            }
        }
    }
}

#[test]
fn missed_guards_do_not_mutate_inputs() {
    let mut a = [5, 4, 3];
    let mut flag = false;
    let mut cursor = 2;
    for n in [-1, 4, i64::MAX] {
        assert!(!local_int_adjacent_pass(&mut a, n, &mut flag));
        assert!(!local_int_min_index(&a, 0, n, &mut cursor));
        assert!(!local_int_shift_above(&mut a, &mut cursor, n.min(0), 0));
        assert_eq!(cursor, 2);
        assert!(!flag);
        assert_eq!(a, [5, 4, 3]);
    }
    assert!(!local_int_fill_run(&mut a, &mut cursor, i64::MAX, 1));
    assert!(!local_int_fill_run(&mut a, &mut cursor, 2, 1));
    assert!(local_int_fill_run(&mut a, &mut cursor, -1, 1));
    assert_eq!((cursor, a), (2, [5, 4, 3]));
    assert!(local_int_fill_run(&mut a, &mut cursor, 1, 1));
    assert_eq!((cursor, a), (3, [5, 4, 1]));
}

#[test]
fn matches_independent_strided_sorts_including_the_search_cutoff() {
    let mut input: Vec<i64> = (0..67).rev().map(|i| i % 19 - 9).collect();
    input[0] = i64::MAX;
    input[16] = i64::MIN;
    for n in 0..=input.len() {
        for gap in [1, 2, 3, 8, 17, 64] {
            let mut expected = input.clone();
            for start in 0..gap {
                let indices = (start..n).step_by(gap);
                let mut values: Vec<_> = indices.clone().map(|i| input[i]).collect();
                values.sort_unstable();
                for (i, value) in indices.zip(values) {
                    expected[i] = value;
                }
            }
            let mut actual = input.clone();
            assert!(local_int_insertion_pass(&mut actual, n as i64, gap as i64));
            assert_eq!(actual, expected, "length {n}, gap {gap}");
        }
    }
    for (n, gap) in [(68, 1), (-1, 1), (4, -1), (4, 0)] {
        let mut actual = input.clone();
        assert!(!local_int_insertion_pass(&mut actual, n, gap));
        assert_eq!(actual, input);
    }
}

#[test]
fn fill_runs_leave_neighbors_intact_and_histograms_preserve_tails() {
    for n in 0..=33 {
        let mut output = [-1; 40];
        let mut pos = 3;
        assert!(local_int_fill_run(&mut output, &mut pos, n, i64::MIN));
        let mut expected = [-1; 40];
        expected[3..3 + n as usize].fill(i64::MIN);
        assert_eq!(output, expected);
        assert_eq!(pos, n + 3);
    }
    let keys = [1, 1, 1, 1, 0, 2, 0, 2, 0, 0, 0, 0, 1, 2, 2];
    for keys in [&keys[..], &keys[4..]] {
        for n in 0..=keys.len() {
            let mut bins = [-4, i64::MAX - 5, 7];
            let mut expected = bins;
            for &key in &keys[..n] {
                expected[key as usize] += 1;
            }
            assert!(kyna_runtime::local_int_histogram(keys, n as i64, &mut bins));
            assert_eq!(bins, expected);
        }
    }
}
