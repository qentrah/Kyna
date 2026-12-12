# Guarded integer loops on Apple M4

The compiler recognizes ordinary Kyna loops over local integer arrays. The SDK and CLI use the same backend. There is no new syntax or platform dependency. Runtime helpers are bundled with the existing runtime. The interactive evaluator is unchanged.

## Scope and safety

- Equality search skips complete groups of eight proven misses. The original loop handles the first possible match, so a match can still trigger arbitrary statements and a later match can observe a changed key.
- A lower-bound loop must shrink the same two endpoints by the same recurrence. The runtime checks the slice and arithmetic range before using unsigned midpoints and conditional selection. It preserves the probe order on unsorted inputs.
- An inclusive prefix scan traverses one checked slice. Every addition remains checked, and earlier writes remain visible to an error handler.
- For a pure conditional sum, let M be the bitwise OR of the unsigned absolute values and C the larger absolute coefficient. Every partial result has magnitude at most the initial magnitude plus N × M × C. An overflowing bound calculation or inconclusive proof sends execution back to the original loop. Only the final verified accumulator is stored. This also catches overflow followed by cancellation. No intermediate result is exposed while speculating.

Tracing runs the original loop. Unknown aliases, impure tests and unrecognized updates keep the existing implementation. The compiler and runtime use safe Rust throughout these changes. The method draws on [bounds-check elimination](https://homes.cs.washington.edu/~bodik/ucb/research/pldi00.html), [control-flow vectorization](https://doi.org/10.1145/3519939.3523701) and [branch-free search](https://arxiv.org/abs/1509.05053).

## Measurements

Release binaries based on 082f1ac with rustc 1.98.1. The independent Kyna Labs suite used 28 paired rounds per row with four deterministic seeds. These are medians over complete batches. The last column divides the elapsed time by query count or element count.

| Workload | Batch | Previous µs | Updated µs | Updated ns per unit |
|---|---:|---:|---:|---:|
| Linear search | 1,024 queries on 8,192 items | 1,641.21 | 330.56 | 322.815 |
| Binary search | 32,768 queries on 65,536 items | 805.48 | 601.00 | 18.341 |
| Inclusive scan | 262,144 items | 98.75 | 65.44 | 0.250 |
| Conditional sum | 262,144 items | 225.29 | 46.58 | 0.178 |

Six alternating warm builds of the full benchmark had medians of 5.55 seconds before and 5.33 seconds after. This includes the host compiler and linker. A separate ARM64 predicate experiment took 334 µs for the linear search batch compared with 301 µs for portable code, so no handwritten assembly was introduced.

The ten comparison workloads had changes between −1.96% and +2.18% across 64 extra pairs. The largest slowdown was Euclid's algorithm in the combined executable. Its isolated loop went from 3,003.83 to 2,991.77 µs in 64 pairs. The cause of the combined result remains unresolved. Repeat measurements on other targets before generalizing.
