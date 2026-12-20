pub(super) struct Origin {
    pub(super) offset: usize,
    pub(super) module: usize,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) line: usize,
    pub(super) column: usize,
}

/// Linked byte starts are sorted. Whitespace belongs to the preceding token.
pub(super) fn lookup(origins: &[Origin], offset: usize) -> &Origin {
    let i = origins
        .partition_point(|origin| origin.offset <= offset)
        .saturating_sub(1);
    &origins[i]
}

/// The end of a diagnostic is exclusive and cannot cross a source module.
pub(super) fn span(origins: &[Origin], start: usize, end: usize) -> (&Origin, &Origin) {
    let first = lookup(origins, start);
    let last = lookup(origins, end.saturating_sub(1));
    if last.module == first.module && last.start >= first.start {
        (first, last)
    } else {
        (first, first)
    }
}
