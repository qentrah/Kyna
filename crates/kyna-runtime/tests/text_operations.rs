use kyna_runtime::{
    text_lower, text_slice, text_slice_len, text_tail, text_tail_len, text_trim, text_upper, Text,
};
use std::rc::Rc;

fn check_ranges(input: &str, bounds: &[i64]) {
    let source: Text = input.into();
    let chars: Vec<_> = input.chars().collect();
    let length = chars.len() as i64;
    let normalize = |n: i64| if n < 0 { length + n } else { n };
    for &start in bounds {
        let a = normalize(start) as usize;
        let expected: String = chars[a..].iter().collect();
        assert_eq!(&*text_tail(source.clone(), start), expected, "from {start}");
        assert_eq!(text_tail_len(source.clone(), start), length - a as i64);
        for &end in bounds {
            let b = normalize(end) as usize;
            if a <= b {
                assert_eq!(text_slice_len(source.clone(), start, end), (b - a) as i64);
                let expected: String = chars[a..b].iter().collect();
                assert_eq!(
                    &*text_slice(source.clone(), start, end),
                    expected,
                    "{start}..{end}"
                );
            }
        }
    }
}

#[test]
fn slices_match_code_point_coordinates_from_either_end() {
    for s in [
        "",
        "ASCII",
        "aأ🌏e\u{301}中",
        "🌱a🌱",
        "\u{85}abc\u{2002}",
        "é",
        "1234中文🌎5678",
    ] {
        let n = s.chars().count() as i64;
        check_ranges(s, &(-n..=n).collect::<Vec<_>>());
    }
}

#[test]
fn distant_offsets_and_short_suffixes_agree_with_scalar_indexing() {
    let bounds: Vec<_> = [
        0, 1, 7, 15, 16, 17, 31, 32, 33, 64, 65, 127, 128, 4095, 4096, 7999, 8000, 8191, 8192,
    ]
    .into_iter()
    .flat_map(|n| [n, -n])
    .collect();
    check_ranges(&"字éأ🌎".repeat(2048), &bounds);
    // The bounded suffix can begin exactly at a four-byte scalar, or
    // inside one when the final characters have different widths.
    for end in ["🌎", "é", "a"] {
        let text = "🌎".repeat(40) + end;
        check_ranges(&text, &(-41..=41).collect::<Vec<_>>());
    }
}

#[test]
fn shared_text_remains_immutable() {
    let header: Text = "X-Trace-Id".into();
    assert_eq!(&*text_upper(header.clone()), "X-TRACE-ID");
    assert_eq!(&*text_lower(header.clone()), "x-trace-id");
    assert_eq!(&*header, "X-Trace-Id");
    assert!(Rc::ptr_eq(&header, &text_trim(header.clone())));
    assert!(Rc::ptr_eq(&header, &text_slice(header.clone(), -10, 10)));
    assert_eq!(&*text_upper("Straße ﬃ ᾂ".into()), "STRAẞE ﬃ ᾊ");
    assert_eq!(&*text_lower("XİΣ🌎".into()), "xiσ🌎");
}
