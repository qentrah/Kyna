# Integer slice passes on Apple M4

Measured against e21d169, with Kyna 1.0.18, rustc 1.98.1 and Zig 0.15.2. The Kyna Labs algorithm project holds the separate benchmark source, raw timings, generated report and research notes. No benchmark, Zig toolchain or assembly dependency is required by the compiler.

## Compiler behavior

The native emitter recognizes strict minimum-index updates, adjacent exchanges, backward shifts, histogram increments and repeated writes through a cursor. It checks binding identities, stride, local ownership and the exact operations. The existing escape analysis excludes shared arrays. The original loop handles tracing, unknown effects and invalid spans. SDK builds and CLI builds use the same emitter.

The runtime uses safe Rust slices. It keeps the first minimum on ties, skips nonwinning blocks of eight, carries the larger value through an adjacent pass, and moves contiguous suffixes with an overlap-safe copy. Strided shifts still move one element at a time. The histogram keeps checked increments in source order so an invalid key or overflow exposes the preceding writes. Failed span guards do not modify program state.

This approach takes ideas from [source matching and rewriting](https://dl.acm.org/doi/pdf/10.1145/3571283), [eliminating redundant array checks](https://homes.cs.washington.edu/~bodik/ucb/research/pldi00.html) and [conditional moves in sorting](https://arxiv.org/abs/2002.05599). The Zig source uses explicit slices and unsigned indexes. Its [ReleaseFast and ReleaseSafe modes](https://ziglang.org/documentation/0.15.2/#Build-Mode) have different safety settings. Both were measured. Kyna retains its checked error semantics throughout.

## Results

Median microseconds per random-input batch, with 20 rotated trials, four seeds and one discarded warmup per executable. These rows compare the same application loops. All five improved in 20 of 20 paired trials. Kyna uses its default compiler settings.

| Sort | Integers | Before | Kyna | Zig ReleaseFast | Zig ReleaseSafe |
|---|---:|---:|---:|---:|---:|
| Bubble | 1,536 | 901.750 | 560.605 | 549.333 | 749.625 |
| Insertion | 1,536 | 313.459 | 118.104 | 176.104 | 224.145 |
| Selection | 1,536 | 1,806.562 | 177.542 | 1,872.750 | 1,809.042 |
| Shell | 32,768 | 3,378.959 | 2,887.146 | 2,465.521 | 2,689.959 |
| Counting | 32,768 | 58.105 | 48.396 | 37.062 | 48.958 |

Ten extra rounds per distribution showed that the cost depends on the data. Ordered insertion rose from 1.105 to 1.396 µs, ordered Shell from 329.875 to 352.833 µs and ordered counting from 55.125 to 58.250 µs. Counting also slowed on reversed input and Shell slowed on four-key data. Selection improved across all four distributions. Do not extrapolate from this host to other machines or programs.

The compiler tests exercise near misses, including changed comparisons, source arrays and steps. Runtime tests verify complete arrays, including odd tails and duplicate minima. CLI tests compare optimized and traced output, bounds diagnostics, overflow source ranges and partial writes.
