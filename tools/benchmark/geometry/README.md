# Geometry host calls

[Issue 76](https://github.com/qentrah/Kyna/issues/76) asks how much a Kyna call costs above the underlying Rust predicate. Both programs check the exact two-coordinate midpoint from [issue 93](https://github.com/qentrah/Kyna/issues/93) before timing. Each iteration updates one coordinate and calls orientation on the same three points. Every four signs must sum to one over the repeating pattern -1, 0, 1, 1. The harness checks 125000 for every batch including warmups. Rust uses black_box on inputs. Kyna includes array mutation, dynamic coordinate conversion, finite checks and the host boundary.

From the repository root with the default target directory on Unix run

```sh
cargo build --locked -p ky
cargo build --locked --release -p kyna-science --example orientation
target/debug/ky build tools/benchmark/geometry/orientation.ky -o target/geometry
python3 tools/benchmark/geometry/compare.py target/geometry target/release/examples/orientation
```

[Apple M4 samples](m4.jsonl) use six launches in alternating order. Startup ends at the first checked output line and includes the intersection. Kernel time is the median of the six process medians of seven 500000-call batches after two warmups each. Build time is excluded. The optional third executable was built with the same midpoint fix before replacing the temporary coordinate vectors in the adapter.

| Fixture | Startup ms | ns per update and call |
|---|---:|---:|
| geom, allocating adapter | 2.360 | 58.834 |
| geom-fast, borrowed coordinates | 2.164 | 14.821 |
| orientation, direct Rust | 2.396 | 1.224 |

The adapter speedup was 3.97×. This microbenchmark does not measure a full simulation or prove exact floating-point intersections for arbitrary coordinate magnitudes.
