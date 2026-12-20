// Give LLVM distinct internal symbols, even for names such as "round" that
// collide with compiler intrinsics. Only rewrite names in the export section.
fn size(input: &mut &[u8]) -> Option<usize> {
    let mut n = 0usize;
    for shift in (0..35).step_by(7) {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        n |= usize::from(byte & 127) << shift;
        if byte < 128 {
            return Some(n);
        }
    }
    None
}
fn put(mut n: usize, out: &mut Vec<u8>) {
    while n >= 128 {
        out.push((n as u8) | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
pub(super) fn rename(module: &[u8], names: &[&str]) -> Option<Vec<u8>> {
    let mut input = module.get(8..)?;
    while !input.is_empty() {
        let original = module.len() - input.len();
        let (&id, rest) = input.split_first()?;
        input = rest;
        let len = size(&mut input)?;
        let (mut section, rest) = input.split_at_checked(len)?;
        input = rest;
        if id != 7 {
            continue;
        }
        let mut exports = vec![];
        let count = size(&mut section)?;
        put(count, &mut exports);
        let mut found = 0;
        for _ in 0..count {
            let length = size(&mut section)?;
            let (name, tail) = section.split_at_checked(length)?;
            let (&kind, tail) = tail.split_first()?;
            section = tail;
            let index = size(&mut section)?;
            let name = if let Some(raw) = name.strip_prefix(b"__kyna_export_") {
                let ordinal = std::str::from_utf8(raw).ok()?.parse::<usize>().ok()?;
                found += 1;
                names.get(ordinal)?.as_bytes()
            } else {
                name
            };
            put(name.len(), &mut exports);
            exports.extend_from_slice(name);
            exports.push(kind);
            put(index, &mut exports);
        }
        if found != names.len() || !section.is_empty() {
            return None;
        }
        let mut output = module[..=original].to_vec();
        put(exports.len(), &mut output);
        output.extend(exports);
        output.extend_from_slice(rest);
        return Some(output);
    }
    None
}
