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

pub fn text_trim(text: Text) -> Text {
    // utf8proc's separators and ASCII whitespace exclude NEXT LINE (U+0085).
    let trimmed = text.trim_matches(|c: char| c != '\u{85}' && c.is_whitespace());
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

// An ASCII prefix or suffix has one byte per scalar even when the rest of
// the text does not. Inspect the requested span before scanning farther.
fn text_offset(text: &str, index: i64) -> Option<usize> {
    let n = usize::try_from(index.unsigned_abs()).ok()?;
    if index >= 0 {
        return forward_offset(text, n);
    }

    let pos = text.len().checked_sub(n)?;
    if text.as_bytes()[pos..].is_ascii() {
        return Some(pos);
    }
    // Decode short suffixes directly. For longer ones, count in bulk
    // inside the largest possible UTF-8 span (four bytes per scalar).
    if n <= 16 {
        return text.char_indices().nth_back(n - 1).map(|(i, _)| i);
    }
    let base = text.ceil_char_boundary(text.len().saturating_sub(n.saturating_mul(4)));
    let suffix = &text[base..];
    let skip = suffix.chars().count().checked_sub(n)?;
    Some(base + forward_offset(suffix, skip)?)
}

fn forward_offset(text: &str, n: usize) -> Option<usize> {
    if text.as_bytes().get(..n)?.is_ascii() {
        return Some(n);
    }
    // The first n bytes contain at most n scalars. Count that prefix in
    // bulk, then advance only by the number of scalars still missing.
    let (prefix, rest) = text.split_at(text.floor_char_boundary(n));
    let remaining = n - prefix.chars().count();
    let mut chars = rest.chars();
    chars.nth(remaining - 1)?;
    Some(text.len() - chars.as_str().len())
}

fn text_range(text: &str, start: i64, end: Option<i64>) -> Option<std::ops::Range<usize>> {
    // For bounds on the same side, walk the intervening scalars just once.
    match end {
        None => Some(text_offset(text, start)?..text.len()),
        Some(stop) if start >= 0 && stop >= start => {
            let first = text_offset(text, start)?;
            let width = text_offset(&text[first..], stop - start)?;
            Some(first..first + width)
        }
        Some(stop) if start <= stop && stop < 0 => {
            let last = text_offset(text, stop)?;
            let first = if start == stop {
                last
            } else {
                text_offset(&text[..last], start - stop)?
            };
            Some(first..last)
        }
        Some(stop) => {
            let first = text_offset(text, start)?;
            let last = text_offset(text, stop)?;
            (first <= last).then_some(first..last)
        }
    }
}

fn slice(text: Text, start: i64, end: Option<i64>) -> Text {
    let Some(range) = text_range(&text, start, end) else {
        let length = text.chars().count() as i64;
        let end = end.unwrap_or(length);
        fail(
            "KTEXT2002",
            &format!("text slice [{start}, {end}) is outside length {length}"),
        );
    };
    if range.len() == text.len() {
        return text;
    }
    text[range].into()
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
