# Native Kyna and Zig on Apple M4

Kyna took 13–27% less time to build the three programs with warm caches than Zig on this Mac. Its median execution times were also lower for the primary inputs. Zig finished the smallest 240-frame simulation sooner. Compared with the previous Kyna CLI, the first build costs more because it prepares a reusable runtime.

| Workload and phase | Previous Kyna (ms) | Kyna (ms) | Zig (ms) |
| --- | ---: | ---: | ---: |
| Trial division, first build | 337.40 | 812.85 | 1618.92 |
| Trial division, warm build | 308.58 | 115.00 | 150.90 |
| Trial division, execution | 41.44 | 41.45 | 41.97 |
| Array append, first build | 310.82 | 670.29 | 1279.73 |
| Array append, warm build | 304.44 | 124.56 | 170.04 |
| Array append, execution | 5.76 | 4.18 | 7.95 |
| Simulation, first build | 340.24 | 701.90 | 1270.77 |
| Simulation, warm build | 338.26 | 146.35 | 169.06 |
| Simulation, execution | 25.30 | 22.20 | 24.97 |

The first build is one observation per toolchain and workload with an empty Kyna runtime cache or Zig global cache. Filesystem and OS caches were left alone. Warm builds are medians of six fresh executable builds from distinct directories. Execution times are medians of 18 runs after two warmups and include process startup. Compiler and execution order rotate. Every build and timed run must produce the expected output. The [raw report](zig-apple-m4.json) includes individual samples, source and compiler hashes, and paired bootstrap intervals.

## What changed

- Both prime counters test consecutive trial divisors through the square root and print 78,498 for a limit of one million. The small lead over Zig was already present in the baseline. With JSON diagnostics enabled at a limit of 200,000, execution fell from 336.41 to 37.55 ms. The runtime now records a checked integer operation’s location only when it fails.
- Both array programs append four million consecutive signed 64-bit integers to an empty growable array, then sum them to 7,999,998,000,000. Kyna recognizes a non-escaping range append and reserves space once. Zig uses standard ArrayList append with the C allocator. Explicitly reserving space in the Zig source would be a different experiment.
- The simulation updates 32,768 actors over 240 frames and verifies a checksum of 1,114,779,253. Kyna can select the new or previous array element for a simple conditional write without branching on the condition. The original checked path remains available for errors and tracing.
- The previous CLI was built from the local checkout before these changes. The new CLI reuses a compiled runtime and resolves default macOS build tools concurrently. For a standalone build with an empty cache, `KYNA_PRECOMPILE_RUNTIME=0` avoids that preparation cost. GUI, science and host-service programs use Cargo and were outside this benchmark.
- Check-only medians including startup changed from 5.73 to 5.61 ms for trial division, 11.48 to 11.44 ms for appends and 8.53 to 8.57 ms for simulation. These samples show little change. [Issue #72](https://github.com/qentrah/Kyna/issues/72) tracks standalone build cost.

## Small inputs and process startup

At 8,192 actors Kyna took 6.63 ms and Zig took 9.53 ms. At 1,024 actors Kyna took 2.00 ms and Zig took 1.90 ms. A [separate run](zig-apple-m4-startup.json) used the same simulation with four warmups and 60 runs per input. One actor for one frame took 1.37 ms in Kyna and 1.21 ms in Zig. With 1,024 actors the gap was similar at 240 frames (2.48 vs 2.32 ms) and reversed at 2,400 frames (9.20 vs 9.37 ms). Startup and fixed setup costs are plausible contributors. These timings include both, so they cannot isolate either cost.

## Reproduction

Use Rust 1.98.1, Zig 0.15.2 and the [benchmark instructions](../../tools/benchmark/README.md#zig-comparison). The Mac run used Zig ReleaseFast with LLVM, libc, the native CPU, and a macOS 15 deployment target because the default target failed to link on the installed SDK. Kyna kept its normal checked arithmetic and rustc optimization level 2. All programs receive their sizes at runtime. Results apply to these workloads and this machine.

```sh
cargo build --release --locked -p ky
python3 tools/benchmark/compare_zig.py --zig-target aarch64-macos.15.0 \
  --baseline-ky /path/to/saved/ky --build-rounds 6 --rounds 18 \
  --output zig-results.json
```
