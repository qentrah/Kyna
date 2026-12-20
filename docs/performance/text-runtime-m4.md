# Searching and slicing text on Apple M4

A case-insensitive search for “kyna” in this repository's README took **22.55 µs** per pass, down from **52.71 µs**. Both versions found the same 30 matching lines. Each pass splits the loaded file, trims and lowercases every line, then calls `textContains`. This measures the whole operation in memory. File I/O, process startup and compilation happen outside the timer.

## Where the time went

[Issue #82](https://github.com/qentrah/Kyna/issues/82) tracks unnecessary scans in `textSlice`. The old implementation counted every Unicode scalar before locating the requested range. It also copied the result through a temporary string. Asking for a preview of a longer file cost more even when the first 80 characters stayed identical.

The runtime now checks only the bytes needed to locate the two boundaries. For a forward offset of *n*, the first *n* bytes contain at most *n* complete scalars. An ASCII prefix gives the answer immediately. Otherwise the runtime counts complete scalars up to a UTF-8 boundary and advances by the missing count. For negative offsets it reads short suffixes backwards. For longer suffixes the last *4n* bytes must contain the last *n* scalars if they exist. Counting within that window avoids a long reverse walk. Invalid ranges still use the full length for `KTEXT2002`.

Full slices and unchanged trims share the original allocation. ASCII case conversion uses copy-on-write to preserve aliases. Mixed text keeps Kyna's single-code-point case rules, including `ß` to `ẞ`. No public signatures changed.

Kyna performs the search and timing. The CLI, public SDK and REPL share the Rust [text runtime](../../crates/kyna-runtime/src/text.rs). The existing [token scanner](../../examples/language/typed_collections.kyna) changes positions as it reads, so moving a constant slice out of a loop only helps some callers. The implementation uses safe Rust [UTF-8 character indices](https://doc.rust-lang.org/std/str/struct.CharIndices.html). Keiser and Lemire's [Unicode at Gigabytes per Second](https://lemire.me/en/publication/arxiv211108692/) provides background on processing groups of bytes. The timings here come from Kyna.

## Paired measurements

Apple M4, macOS arm64, rustc 1.98.1. The baseline is `209f157`, including the compiler and sorting updates. Both CLIs were built with `cargo build --locked -p ky` and compiled the same native Kyna program with the default optimization level 2. One warmup per binary preceded 16 paired rounds in alternating order.

Times are median nanoseconds per operation. Each search sample averages 200 passes. Other operations include a result length check and a running sum. Each batch is checked against a Python reference count. Speedup divides the baseline median by the new median. Wins count pairs with lower elapsed time.

| Operation | Before (ns) | After (ns) | Speedup | Wins |
|---|---:|---:|---:|---:|
| Search all README lines | 52706.98 | 22552.50 | 2.34× | 16/16 |
| First 80 characters | 425.77 | 39.70 | 10.72× | 16/16 |
| First 80, README repeated 16 times | 4969.53 | 39.99 | 124.27× | 16/16 |
| First 80, README repeated 64 times | 19267.08 | 40.93 | 470.69× | 16/16 |
| Last 24 characters | 1803.72 | 31.29 | 57.64× | 16/16 |
| Eight characters at index 4800 | 1063.24 | 187.90 | 5.66× | 16/16 |
| Eight characters at index −4800 | 1051.75 | 488.51 | 2.15× | 16/16 |
| Lowercase an ASCII header | 174.42 | 31.36 | 5.56× | 16/16 |
| Trim an already clean header | 27.83 | 8.74 | 3.19× | 16/16 |
| Trim and uppercase a multilingual greeting | 142.26 | 113.59 | 1.25× | 16/16 |
| Trim a padded greeting | 30.05 | 30.45 | 0.99× | 8/16 |
| Uppercase the README | 38627.50 | 17510.21 | 2.21× | 16/16 |
| Return the full README and count it | 8241.41 | 299.82 | 27.49× | 16/16 |
| Slice a four-letter word | 64.82 | 45.46 | 1.43× | 16/16 |
| Mixed-script message ending | 1761.70 | 38.05 | 46.30× | 16/16 |
| First eight multilingual characters | 803.17 | 38.86 | 20.67× | 16/16 |
| Eight characters near the multilingual end | 3995.93 | 40.27 | 99.24× | 16/16 |
| One character at index −4096 | 2395.98 | 1063.66 | 2.25× | 16/16 |
| Eight characters at index −8000 | 928.04 | 817.89 | 1.13× | 16/16 |

The padded trim split evenly across the pairs. Its median increased by 0.40 ns. The large preview ratio reflects a fixed-size request against repeated input, and does not predict the speedup for a full search. The README contains 9,571 bytes and 9,531 Unicode scalars. The multilingual stress input repeats `字éأ🌎` 2,048 times.

## Reproduction

Build the baseline and modified CLIs in separate target directories. Pass their executable paths to the [paired runner](../../tools/benchmark/compare_text.py) from this checkout.

```sh
python3 tools/benchmark/compare_text.py "$BEFORE_KY" "$AFTER_KY" --output text-results.json
cargo test --locked -p ky -p kyna-runtime --test text_operations
```

[Raw samples](text-runtime-m4.json) include the program, README and CLI hashes, batch sizes and expected results. The runtime tests compare slices to a character-vector reference. The CLI tests compare native output and REPL output for mixed scripts, invalid ranges and extreme signed indices.
