# Kyna benchmark reports on Apple M4

Measured on macOS 27.2.1 arm64 using the same local Kyna 1.0.16 release binary throughout, Rust 1.98.1, Zig 0.15.2 and PostgreSQL 17.11. The results describe this machine and these inputs. [Reproduce the suites](../../../tools/benchmark/README.md#platform-and-calculation-reports).

## 1. Platform and native programs

[Platform samples](platform.json) include nine measured runs per case after one warmup. The empty-cache observation is a separate single run. Times include process startup for commands and native fixtures. Each throughput figure divides the work per batch by its median elapsed time.

| Kyna task | Work per sample | Median elapsed | Throughput |
| --- | --- | ---: | ---: |
| Empty runtime cache | Compile stream program once | 631.58 ms¹ | — |
| Warm runtime cache | Compile stream program | 88.92 ms | — |
| CLI check | One valid file | 3.76 ms | — |
| Format | One small function on stdin | 3.69 ms | — |
| Type error | Verify code and byte span | 3.66 ms | — |
| Runtime error tree | Verify operator and three frames | 2.29 ms | — |
| Output stream | 50,000 ordered lines | 16.40 ms | 3.05 million lines/s |
| External Rust SDK | 1,000 valid and 1,000 invalid checks | 7.59 ms | 263,440 checks/s |
| HMAC-SHA256 | 5,000 valid and 5,000 altered messages | 5.82 ms | 1.72 million verifications/s |
| Live PostgreSQL | 25 bound queries with fresh connections | 29.56 ms | 846 queries/s |
| HTTP health | 100 serial loopback requests | 8.25 ms | 12,125 requests/s |
| Chunked echo | 8 uploads of 256 KiB each, full echo verified | 2.36 ms | 847 MiB uploaded/s |

¹ Single measurement. Database setup and server startup are excluded. HTTP uses fresh connections. The stream rate includes Python reading and validating each line. Chunked upload timing includes downloading the echoed body. The Kyna handler receives the complete buffered request. [Incremental HTTP reads are tracked in #78](https://github.com/qentrah/Kyna/issues/78).

The formatter produced identical output on its second pass. Type diagnostics identified `false` with KSEM1202. Remainder by zero produced KRT2201 at the operator with frames in order from `inner` to `outer` to the module. The server returned 413 for a declared body above 1 MiB. Bound SQL preserved an apostrophe in a text value. These are regression checks for specific behaviors. They do not certify overall security.

[Native samples](native.json) contain six warm builds and twelve executions per program, with two execution warmups. Each fresh build uses a new source and destination directory. Each timed executable must produce the expected output.

| Native workload | Kyna warm build | Zig warm build | Kyna run | Zig run |
| --- | ---: | ---: | ---: | ---: |
| Primes through one million | 106.74 ms | 141.64 ms | 41.01 ms | 41.83 ms |
| Append and sum four million integers | 122.70 ms | 171.03 ms | 4.31 ms | 7.74 ms |
| 32,768 actors over 240 frames | 148.30 ms | 167.01 ms | 21.99 ms | 24.73 ms |

With 8,192 actors Kyna took 6.53 ms and Zig 9.37 ms. At 1,024 actors Zig took 1.99 ms and Kyna 2.05 ms. The dedicated programs use different allocation strategies. The small prime execution gap is workload-specific.

## 2. Calculation throughput

[Arithmetic samples](calculations.json) include 12 runs per language after a warmup. Each executable receives the same iteration count and seed. Every run must match a separate Python checksum. Rust used optimization level 2. Zig used ReleaseFast with LLVM, libc and native CPU targeting macOS 15. Kyna retained checked integer arithmetic. Results include process startup, branches, checksum work and loop control.

| Designated integer operation | Kyna median | Kyna million/s | Rust million/s | Zig million/s |
| --- | ---: | ---: | ---: | ---: |
| Addition | 29.36 ms | 681.19 | 807.05 | 994.26 |
| Subtraction | 29.40 ms | 680.38 | 805.83 | 814.65 |
| Multiplication | 40.40 ms | 495.05 | 515.25 | 516.21 |
| Remainder | 75.35 ms | 265.42 | 265.40 | 265.73 |

For addition, divide 20,000,000 designated evaluations by 0.0293605625 seconds. That gives about 681,185,859 evaluations per second, or 681.19 million/s and 0.681 billion/s. The three remainder rates differ by less than 0.2%.

For the prime program an independent sieve counts 67,740,404 remainder evaluations and verifies 78,498 primes. Dividing by 0.0410080625 seconds gives **1.652 billion remainder evaluations/s** for Kyna. Zig reached **1.619 billion/s**. Trial division uses a different operand sequence and dependency pattern from the checksum loop. Neither workload measures a processor's peak instruction rate.
