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

## Standalone release builds

Run `python3 tools/benchmark/phases/standalone.py target/builds.json` for [#72](https://github.com/qentrah/Kyna/issues/72). Each permutation uses a fresh runtime cache for each mode, followed by a second compilation to a new output path. Cold refers only to that cache. The OS and Rust installation stay warm. All 36 binaries returned 5,133 primes. The CLI uses the release profile.

| Median on Apple M4, ms | Cold wall | Warm wall | Cold runtime preparation | Warm rustc including linking |
|---|---:|---:|---:|---:|
| Automatic | 853.9 | 152.2 | 707.9 | 97.0 |
| Required runtime cache | 856.3 | 152.7 | 705.2 | 96.4 |
| Inline runtime | 324.8 | 332.2 | 0.016 | 267.3 |

[Individual samples](standalone-m4.json) include frontend check, code emission, toolchain resolution, runtime preparation, generated source write and the rustc invocation. Link time is included in rustc because the compiler launches the linker internally. In automatic mode the warm check and emission medians were 0.202 and 0.056 ms. External wall time also includes CLI startup, measurement output and publication. The nested `native_stages` in `ky build --metrics-file` are parts of `native_build` and should not be added to it.

## Repeated native MIR inspection

[Issue #110](https://github.com/qentrah/Kyna/issues/110) surfaced while inspecting network examples. Cargo saw the bundled services crate at a new path for every inspection. The compiler now keeps bundled dependencies under a locked cache directory and creates a private application and output listing for each run.

```sh
python3 tools/benchmark/phases/inspect_mir.py target/debug/ky --baseline "$OLD_KY"
```

On Apple M4 with the same warm Cargo target and dev CLIs, the median repeat time for `ky mir` fell from 5.447 s at `de74341` to 1.261 s at `7bcab85` (4.32×). [Raw timings and hashes](inspect-m4.json) cover two alternating one-line JSON programs. Each CLI ran once before five measured repeats. The older CLI ran first to avoid repeatedly invalidating the newer cache. The measurements include process startup, Cargo, native compilation and reading the complete listing. They do not measure application execution or cold builds.

Both compilers produced byte-identical listings per program. Two concurrent inspections on the new CLI reproduced the corresponding hashes. The listing includes the temporary input path, so hashes are compared within the same run. Access to the shared dependency directory is serialized.
