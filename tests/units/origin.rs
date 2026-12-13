mod unit;
use unit::{lookup, span, Origin};

fn token(offset: usize, module: usize, start: usize) -> Origin {
    Origin {
        offset,
        module,
        start,
        end: start + 1,
        line: 1,
        column: start + 1,
    }
}

#[test]
fn gaps_and_exclusive_ends_keep_the_source_token() {
    let tokens = [token(0, 0, 3), token(13, 0, 8), token(15, 1, 2)];
    assert_eq!(lookup(&tokens, 12).start, 3);
    assert_eq!(span(&tokens, 0, 13).1.start, 3);
    assert_eq!(span(&tokens, 0, 14).1.start, 8);
    assert_eq!(span(&tokens, 0, 16).1.start, 3);
    assert_eq!(span(&tokens, 13, 13).1.start, 8);
    assert_eq!(span(&tokens, 13, 14).1.start, 8);
    assert_eq!(lookup(&tokens, usize::MAX).module, 1);
    let t = lookup(&tokens, 13);
    assert_eq!((t.line, t.column, t.end), (1, 9, 9));
}

#[test]
fn reference_lookup_matches_sparse_offsets() {
    let tokens: Vec<_> = (0..256).map(|i| token(i * 7, 0, i)).collect();
    for i in 0..1800 {
        assert_eq!(lookup(&tokens, i).start, (i / 7).min(255));
    }
}

#[cfg(not(test))]
fn main() {
    let tokens: Vec<_> = (0..4096).map(|i| token(i * 7, 0, i)).collect();
    let t = lookup(&tokens, 7);
    assert_eq!((t.line, t.column, t.end), (1, 2, 2));
    measure("single byte span", 100000, 2048, || {
        let i = std::hint::black_box(14336);
        span(&tokens, i, std::hint::black_box(i + 1)).1.start
    });
    measure("wide span", 100000, 3072, || {
        span(
            &tokens,
            std::hint::black_box(14336),
            std::hint::black_box(21505),
        )
        .1
        .start
    });
}
#[cfg(not(test))]
include!("measure.rs");
