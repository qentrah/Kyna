use text_index::{text_offset, text_range};

/// Kyna strings are immutable. Binding reads share the same UTF-8 allocation.
pub type Text = std::rc::Rc<str>;

pub fn text_len(text: Text) -> i64 {
    text.chars().count() as i64
}

pub fn text_from_code_point(value: i64) -> Text {
    let scalar = u32::try_from(value)
        .ok()
        .and_then(char::from_u32)
        .unwrap_or_else(|| fail("KTEXT2005", "expected a Unicode scalar value"));
    let mut bytes = [0; 4];
    Text::from(&*scalar.encode_utf8(&mut bytes))
}

pub fn text_code_point_at(text: Text, index: i64) -> i64 {
    let Some(scalar) = text_offset(&text, index).and_then(|offset| text[offset..].chars().next()) else {
        let length = text.chars().count();
        fail("KTEXT2006", &format!("text index {index} is outside length {length}"));
    };
    i64::from(u32::from(scalar))
}

pub fn text_contains(text: Text, needle: Text) -> bool {
    text.contains(&*needle)
}

fn trimmed_text(text: &str) -> &str {
    // Printable ASCII at both ends rules out any trimming.
    if let [b'!'..=b'~', .., b'!'..=b'~'] = text.as_bytes() {
        return text;
    }
    // utf8proc's separators and ASCII whitespace exclude NEXT LINE (U+0085).
    text.trim_matches(|c: char| c != '\u{85}' && c.is_whitespace())
}

pub fn text_trim_len(text: Text) -> i64 {
    trimmed_text(&text).chars().count() as i64
}

pub fn text_trim(text: Text) -> Text {
    let trimmed = trimmed_text(&text);
    if trimmed.len() == text.len() {
        text
    } else {
        trimmed.into()
    }
}

// Preserve Kyna's one-scalar mappings in mixed text. Reserve the original
// byte count since most mappings keep the same encoded length.
fn map_text(text: &str, map: impl Fn(char) -> char) -> Text {
    let mut output = String::with_capacity(text.len());
    output.extend(text.chars().map(map));
    output.into()
}

pub fn text_lower(mut text: Text) -> Text {
    if text.is_ascii() {
        std::rc::Rc::make_mut(&mut text).make_ascii_lowercase();
        return text;
    }
    map_text(&text, |c| {
        if c.is_ascii() {
            c.to_ascii_lowercase()
        } else {
            c.to_lowercase().next().unwrap()
        }
    })
}

fn simple_upper(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_uppercase();
    }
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

pub fn text_upper(mut text: Text) -> Text {
    if text.is_ascii() {
        std::rc::Rc::make_mut(&mut text).make_ascii_uppercase();
        return text;
    }
    map_text(&text, simple_upper)
}

pub fn text_replace(text: Text, needle: Text, replacement: Text) -> Text {
    if needle.is_empty() {
        fail("KTEXT2003", "replacement needle cannot be empty");
    }
    text.replace(&*needle, &replacement).into()
}

fn checked_slice(text: &str, start: i64, end: Option<i64>) -> &str {
    let Some(range) = text_range(text, start, end) else {
        let length = text.chars().count() as i64;
        let end = end.unwrap_or(length);
        fail(
            "KTEXT2002",
            &format!("text slice [{start}, {end}) is outside length {length}"),
        );
    };
    &text[range]
}

fn slice(text: Text, start: i64, end: Option<i64>) -> Text {
    let part = checked_slice(&text, start, end);
    if part.len() == text.len() {
        return text;
    }
    part.into()
}

pub fn text_slice_len(text: Text, start: i64, end: i64) -> i64 {
    let part = checked_slice(&text, start, Some(end));
    // Validated bounds measured from the same end are already scalar offsets.
    if (start < 0) == (end < 0) {
        end - start
    } else {
        part.chars().count() as i64
    }
}

pub fn text_tail_len(text: Text, start: i64) -> i64 {
    checked_slice(&text, start, None).chars().count() as i64
}

pub fn text_slice(text: Text, start: i64, end: i64) -> Text {
    slice(text, start, Some(end))
}

pub fn text_tail(text: Text, start: i64) -> Text {
    slice(text, start, None)
}

#[cfg(test)]
mod text_tests {
    use super::*;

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
