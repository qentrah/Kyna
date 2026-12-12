# Checking, building and launching

![Elapsed time by phase and language. Shorter bars are faster within a panel.](comparison.png)

Median elapsed milliseconds on Apple M4, arm64 macOS 27.2.1. Each cell has six measured samples after one warmup. [Raw data and source fingerprints](results.json).

| Phase | Kyna | Rust | Go |
|---|---:|---:|---:|
| Check | 25.24 | 54.86 | — |
| Build | 296.46 | 115.16 | 109.03 |
| First launch | 210.38 | 105.60 | 231.54 |
| Repeat launch | 6.73 | 4.32 | 5.29 |

Kyna took about 2.6 times as long as Rust to build the prime program. The first launch took 210 ms for Kyna. Repeating the launch on the same executable took 6.73 ms. This distinction applies to all three implementations. Neither measurement isolates the prime loop's CPU time.

## Reproduction and interpretation

Run `make bench-compare` from the repository root with Python, Rust and Go installed. The command builds the dev CLI and writes fresh JSON under `target/local-bench/`. The recorded CLI was built from clean language sources at `4ceb5c7` with dev debug info and incremental compilation disabled. Its SHA-256 and the Rust and Go versions are in the raw data.

- Checking runs `ky check` on the local suite’s type-heavy multi-file fixture and `rustc --emit=metadata` on its single-file companion with inline modules. Both compiled fixtures print 36. The APIs, file topology and CLI build profiles differ. Go checking is unmeasured.
- Building runs from source to a fresh executable. The Kyna standalone backend emits Rust, includes its runtime and invokes rustc. The Rust reference uses optimization level 2 with LTO and bitcode disabled and abort-on-panic. Go uses its default optimized build with a warm standard-library cache and a per-round source comment to force application compilation.
- Each prime implementation counts through 50,000 using trial division. Every first and repeated launch must print 5,133. The supplied Rust companion uses i32 and an iterator count, the Go companion uses int64, and Kyna uses its language-level int. The algorithm and output match; generated instructions can differ.
- The six rounds cover all permutations of compiler order. Each newly built executable runs twice in immediate succession. Wall time includes process creation, output capture and exit. OS first-launch overhead, binary layout and application work are combined. Limit conclusions to this host and these programs.

The [inventory](../INVENTORY.md) links the other language workloads and identifies separately collected references.
