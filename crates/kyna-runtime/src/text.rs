/// Kyna strings are immutable. Binding reads share the same UTF-8 allocation.
pub type Text = std::rc::Rc<str>;

pub fn text_len(text: Text) -> i64 {
    if text.is_ascii() {
        text.len() as i64
    } else {
        text.chars().count() as i64
    }
}

pub fn text_with_prefix(prefix: &str, suffix: impl std::fmt::Display) -> Text {
    use std::fmt::Write;
    // Reserve enough space for any decimal i64, including its sign.
    let mut result = String::with_capacity(prefix.len() + 20);
    result.push_str(prefix);
    write!(result, "{suffix}").expect("writing to a String");
    result.into()
}

pub fn text_contains(text: Text, needle: Text) -> bool {
    text.contains(&*needle)
}

pub fn text_trim(text: Text) -> Text {
    // utf8proc's separators and ASCII whitespace exclude NEXT LINE (U+0085).
    text.trim_matches(|c: char| c != '\u{85}' && c.is_whitespace())
        .into()
}

pub fn text_lower(text: Text) -> Text {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap())
        .collect::<String>()
        .into()
}

fn simple_upper(c: char) -> char {
    let mut mapped = c.to_uppercase();
    let first = mapped.next().unwrap();
    if mapped.next().is_none() {
        return first;
    }
    // Kyna uses utf8proc's one-code-point case mapping. Rust's full casing
    // expands ligatures and Greek letters with iota subscript into sequences.
    match c {
        'ß' => 'ẞ',
        '\u{1f80}'..='\u{1f87}' | '\u{1f90}'..='\u{1f97}' | '\u{1fa0}'..='\u{1fa7}' => {
            char::from_u32(c as u32 + 8).unwrap()
        }
        '\u{1fb3}' => '\u{1fbc}',
        '\u{1fc3}' => '\u{1fcc}',
        '\u{1ff3}' => '\u{1ffc}',
        _ => c,
    }
}

pub fn text_upper(text: Text) -> Text {
    text.chars().map(simple_upper).collect::<String>().into()
}

pub fn text_replace(text: Text, needle: Text, replacement: Text) -> Text {
    if needle.is_empty() {
        fail("KTEXT2003", "replacement needle cannot be empty");
    }
    text.replace(&*needle, &replacement).into()
}

fn slice(text: &str, start: i64, end: Option<i64>) -> Text {
    let ascii = text.is_ascii();
    let length = if ascii { text.len() } else { text.chars().count() } as i64;
    let end = end.unwrap_or(length);
    let normalize = |index: i64| if index < 0 { length + index } else { index };
    let first = normalize(start);
    let last = normalize(end);
    if first < 0 || last < first || last > length {
        fail(
            "KTEXT2002",
            &format!("text slice [{start}, {end}) is outside length {length}"),
        );
    }
    if ascii {
        return text[first as usize..last as usize].into();
    }
    text.chars()
        .skip(first as usize)
        .take((last - first) as usize)
        .collect::<String>()
        .into()
}

pub fn text_slice(text: Text, start: i64, end: i64) -> Text {
    slice(&text, start, Some(end))
}

pub fn text_tail(text: Text, start: i64) -> Text {
    slice(&text, start, None)
}

#[cfg(test)]
mod text_tests {
    use super::*;

    #[test]
    fn ascii_slices_and_integer_suffixes_keep_text_semantics() {
        assert_eq!(text_len("abc".into()), 3);
        assert_eq!(&*text_slice("abc".into(), -3, -1), "ab");
        assert_eq!(&*text_tail("abc".into(), 3), "");
        assert_eq!(&*text_slice("".into(), 0, 0), "");
        assert_eq!(&*text_with_prefix("猫", i64::MIN), "猫-9223372036854775808");
    }

    #[test]
    fn unicode_coordinates_and_case_mapping_match_reference() {
        assert_eq!(text_len("𐐀é".into()), 2);
        assert_eq!(&*text_slice("𐐀猫Z".into(), -2, -1), "猫");
        assert_eq!(&*text_tail("𐐀猫Z".into(), -1), "Z");
        assert_eq!(&*text_upper("aßﬃᾂ".into()), "Aẞﬃᾊ");
        assert_eq!(&*text_lower("İΟΣ".into()), "iοσ");
        assert_eq!(&*text_trim("\t\u{85} \u{2002}".into()), "\u{85}");
    }
}
