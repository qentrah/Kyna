# Compiler integration on Apple M4

The release CLI at `aa26770` includes the compiler optimizations and PRs #57, #58, #65 and #69. The [raw measurements](compiler-integration-m4.json) record the compiler hashes and individual samples. The previous reports used different CLI builds and cache settings.

## Generated code

The separate Kyna Labs project compiled the same 14-algorithm program with the optimized compiler at `e516226` and the combined build. The Mach-O `__TEXT,__text` instruction sections matched byte for byte. Across four executables, 520 boundary runs passed. The [slice experiment](integer-slices-m4.md) describes the inputs and guards.

Median microseconds for random input across 20 rotated trials with four seeds, after one warmup per executable. The first column of times predates the slice passes.

| Sort | Before slice passes (`e21d169`) | Optimized (`e516226`) | Integrated | Zig 0.15.2 ReleaseFast |
|---|---:|---:|---:|---:|
| Bubble | 914.19 | 547.37 | 555.81 | 551.44 |
| Insertion | 301.06 | 113.12 | 109.48 | 159.46 |
| Selection | 1,708.23 | 178.92 | 176.25 | 1,835.62 |
| Shell | 3,413.60 | 2,937.50 | 2,944.04 | 2,471.25 |
| Counting | 57.52 | 47.75 | 47.94 | 36.75 |

Ordered data remains a tradeoff. Insertion rose from 1.15 to 1.33 µs, Shell from 335.90 to 362.83 µs and counting from 55.83 to 57.62 µs relative to `e21d169`. Small timing differences between the two builds with identical instructions can reflect measurement noise.

## Builds and HTTP

The [phase runner](../../tools/benchmark/phases/compare.py) measured six orders after warmup. With automatic runtime caching, the median Kyna type check took 9.24 ms, the prime build took 106.10 ms, first launch took 110.00 ms and repeat launch took 4.74 ms. These measurements include process launch. A cold dependency build costs more.

The [outbound request check](../../tests/tooling/verify_http_pool.py) compared the integrated CLI against `e516226` with isolated build caches. Each process made 64 loopback requests. Eight alternating trials after warmup used one TCP connection per process instead of 64. Median batch time fell from 14.16 to 8.88 ms (4,520 to 7,204 requests/s). Other local verification ran concurrently, so treat throughput as indicative. The check also verified that headers, cookies and staged executables stayed isolated.

The separate [forwarding comparison](../../tools/benchmark/http_compare/README.md) ran six orders per payload. Median sequential requests per second follow. The client opened a new downstream connection per request. All three servers reused their upstream connections.

| Reply | Kyna | Rust | Go |
|---|---:|---:|---:|
| 2 bytes | 6,959 | 7,872 | 7,000 |
| 128 KiB | 4,802 | 5,196 | 4,287 |

These results cover buffered loopback HTTP. They do not measure concurrent scheduling or streaming.
