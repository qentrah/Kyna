mod unit;
use unit::{text_offset, text_range};

#[test]
fn scalar_boundaries_agree_with_an_independent_table() {
    for text in [
        String::new(),
        "ascii".repeat(9),
        "aé中🙂".repeat(20),
        "e\u{301}🙂".repeat(17),
    ] {
        let mut offsets: Vec<_> = text.char_indices().map(|(i, _)| i).collect();
        offsets.push(text.len());
        let n = offsets.len() as i64 - 1;
        let at = |i: i64| {
            offsets
                .get(if i < 0 { (n + i) as usize } else { i as usize })
                .copied()
        };
        for i in -n - 2..=n + 2 {
            assert_eq!(text_offset(&text, i), at(i));
            assert_eq!(text_range(&text, i, None), at(i).map(|a| a..text.len()));
            for j in -n - 2..=n + 2 {
                let expected = at(i).zip(at(j)).filter(|(a, b)| a <= b).map(|(a, b)| a..b);
                assert_eq!(text_range(&text, i, Some(j)), expected, "{i}..{j}");
            }
        }
    }
}

#[test]
fn extreme_coordinates_do_not_wrap() {
    for i in [i64::MIN, i64::MAX] {
        assert_eq!(text_offset("🙂", i), None);
        assert_eq!(text_range("🙂", 0, Some(i)), None);
    }
}

#[cfg(not(test))]
fn main() {
    let text = "aé中🙂".repeat(2048);
    measure("mixed prefix", 10000, 10240, || {
        text_offset(std::hint::black_box(&text), 4096).unwrap()
    });
    measure("mixed suffix", 10000, 10240, || {
        text_offset(std::hint::black_box(&text), -4096).unwrap()
    });
    measure("small range", 100000, 10, || {
        text_range(std::hint::black_box(&text), 4, Some(8))
            .unwrap()
            .len()
    });
}
#[cfg(not(test))]
include!("measure.rs");
