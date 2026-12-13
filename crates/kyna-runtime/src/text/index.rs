// An ASCII prefix or suffix has one byte per scalar even when the rest of
// the text does not. Inspect the requested span before scanning farther.
pub(super) fn text_offset(text: &str, index: i64) -> Option<usize> {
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

pub(super) fn text_range(
    text: &str,
    start: i64,
    end: Option<i64>,
) -> Option<std::ops::Range<usize>> {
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
