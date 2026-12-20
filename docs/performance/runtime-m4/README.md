# Kyna runtime measurements on Apple M4

13 December 2026 · [Raw samples, executable hashes and tool versions](samples.json) · [Paired runner](../../../tools/benchmark/platform/compare_runtime.py)

The largest change was in repeated database calls. A process making 25 local PostgreSQL queries finished in 7.80 ms, down from 32.31 ms. Each of the 12 pairs favored the new build. The 120-task program improved in both runs. The 12-task program showed no consistent improvement.

## Process time

Each number is the median of 12 launches after a warmup. The two release CLIs compiled identical sources before timing. The runner alternated their order and checked each process's output, including both copies of the task list. Elapsed time includes startup, I/O and exit.

| Workload | Previous ms | New ms | Time saved | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| [25 PostgreSQL queries](../../../tools/benchmark/platform/postgres.ky) | 32.31 | 7.80 | 75.8% | 12/12 |
| [500,000 text iterations](../../../tools/benchmark/platform/text.ky) | 133.69 | 40.17 | 70.0% | 12/12 |
| [1,000 SQLite reads plus setup](../../../tools/benchmark/platform/sqlite.ky) | 61.02 | 21.51 | 64.8% | 12/12 |
| [50,000 JSON round trips](../../../tools/benchmark/platform/json.ky) | 61.33 | 29.97 | 51.1% | 12/12 |
| [120 tasks, 200 saves](../../../tools/benchmark/todo/tasks.ky) | 15.25 | 13.97 | 8.4% | 9/12 |
| 12 tasks, 20 saves | 4.35 | 4.23 | 2.8% | 7/12 |

The PostgreSQL fixture uses a disposable Unix socket with TLS disabled. It measures repeated use of one connection string, so the TLS cache and remote latency remain unmeasured. The SQLite fixture repeatedly reads a single row from a new local database. The text loop combines a literal prefix, integer formatting, ASCII slicing and length checks. Its result cannot be attributed to any single change. The task timings include repeated file replacement and varied from 9.49 to 24.76 ms for the new 120-task program. No pause was attributed to garbage collection.

An [isolated repeat with the same binary hashes](tasks-repeat.json) measured 12.73 → 9.59 ms for 120 tasks and 4.00 → 4.15 ms for 12 tasks. The smaller workload reversed direction, so treat that difference as inconclusive.

The [separate five-language run](todo-ram.json) used a temporary RAM volume for both the programs and their task files because the host was low on storage. With 120 tasks Kyna took 7.64 ms, Rust 6.07 ms and C++ 6.56 ms. This comparison only applies to that RAM-backed filesystem.

## HTTP with eight clients

The [Kyna server](../../../tools/benchmark/http/server.ky) ran with eight workers. The [Go client](../../../tools/benchmark/http/bench.go) checked every status and byte. Each row shows the median of eight paired batches. Server CPU includes launch and 80 warmups. Request rate and p95 cover the timed requests only. Persistent batches made 10,000 requests with zero new connections. Fresh batches opened 500 connections for 500 requests.

| Route and connection | CPU ms before → after | CPU saved | Requests/s before → after | p95 µs before → after |
| --- | ---: | ---: | ---: | ---: |
| Health, persistent | 179.13 → 149.34 | 16.6% | 110,491 → 112,815 | 118.5 → 116.5 |
| 64 KiB echo, persistent | 340.35 → 293.27 | 13.8% | 25,168 → 25,243 | 588 → 596 |
| Health, fresh | 28.21 → 26.07 | 7.6% | 19,667 → 19,213 | 528 → 548 |
| 64 KiB echo, fresh | 47.42 → 41.81 | 11.8% | 12,465 → 12,496 | 1,003 → 976 |

CPU fell in all 32 pairs. Fresh health throughput fell 2.3% and p95 increased 3.8%. Persistent echo p95 rose 1.4%. Recheck connection setup and latency under a sustained load before drawing a throughput conclusion. These measurements cover two simple handlers on loopback. They do not establish parity with other servers or measure worker capacity.

## Implementation and limits

- Kyna programs own the loops, queries, handlers and task updates. The Rust runtime uses Serde to read and write Kyna values directly, including JSON files and HTTP JSON bodies. It keeps cycle, encoding depth and finite-number checks. Parsing retains the existing Serde JSON recursion limit. File encoding completes before truncation. Other host operations can still request a separate data tree.
- The Rust database host keeps at most one idle PostgreSQL backend and one eligible SQLite reader per thread. PostgreSQL resets the session and discards prepared statements on return. SQLite reuses prepared statements for ordinary reads on Unix and within an explicit transaction. See [isolation and platform behavior](../../database.md) and [SQLite issue #59](https://github.com/qentrah/Kyna/issues/59).
- The native compiler recognizes a single return of a plain HTTP response containing a literal or the request's method, path or body. The Rust dispatcher can then borrow the literal or move the incoming string. Parsed headers and routing still have costs. Middleware, streaming, observable heap counters, other handlers and interactive sessions retain ordinary object semantics. The routing order and idle connection limits are unchanged. See [HTTP CPU profiling #118](https://github.com/qentrah/Kyna/issues/118) and [worker scheduling #60](https://github.com/qentrah/Kyna/issues/60).
- The runtime checks ASCII before using byte offsets and counts Unicode scalar values otherwise. The ASCII check itself scans the string. Native code can borrow literal prefixes, and the interactive runtime shares the integer suffix helper.

## Reproduction

Use the [paired benchmark instructions](../../../tools/benchmark/README.md#paired-runtime-comparison). Python launches the two builds, validates the outputs and starts a temporary PostgreSQL 17 cluster. Go drives HTTP. Both compilers came from a working tree with uncommitted changes at `17d7668`. The baseline was built before these changes. The commit alone cannot reconstruct those binaries. The host had limited free space and workspace tests ran during part of the build session. Treat the figures as local measurements. Repeat on a clean checkout before publication.

## Kyna and six other languages

[Open the interactive comparison](languages.html) to switch workload sizes, routes, HTTP connection policies and arithmetic units. It is a standalone snapshot with the medians embedded. The data comes from the [native fixtures](native.json), [integer kernels](arithmetic.json), [persistent HTTP batches](http-keep.json), [fresh HTTP batches](http-fresh.json) and [RAM-backed task list](todo-ram.json). The Kyna release compiler matches the candidate hash above. The HTTP server matches the candidate server hash, and the Go and Rust reference hashes match the [previous comparison](../../../tools/benchmark/http/cpu-long.json).

The native runner rotates the order of execution and checks every result, including two warmups per program. Programs use the repository's existing implementations and their respective allocation strategies. Kyna keeps checked integers. Rust uses optimization level 2, C++ uses Apple Clang with C++17 and -O2, and Zig uses ReleaseFast with LLVM and libc. The array fixture has only Kyna and Zig versions. The arithmetic runner uses a separate Python checksum. The HTTP comparison exercises the simple handler optimization on loopback. Its samples are independent of the before-and-after measurements above.

Run these commands at the repository root with Zig 0.15.2 on PATH on the measured Mac target. For HTTP, first build the three binaries in the [HTTP instructions](../../../tools/benchmark/http/README.md#reproduce). The five-language task run used the [task runner](../../../tools/benchmark/todo/measure.py) with a RAM-backed temporary directory.

```sh
python3 tools/benchmark/compare_native_languages.py --zig-target aarch64-macos.15.0 --output target/native-languages.json
python3 tools/benchmark/arithmetic/measure.py --ky target/release/ky --skip-lua --zig zig --zig-target aarch64-macos.15.0 --iterations 20000000 --rounds 12 --output target/arithmetic.json
python3 tools/benchmark/http/compare.py --kyna target/kyna-http --go target/go-http --rust target/http-reference/release/http-reference --clients 8 --rounds 8 --keep --count 10000 --output target/http-keep.json
python3 tools/benchmark/http/compare.py --kyna target/kyna-http --go target/go-http --rust target/http-reference/release/http-reference --clients 8 --rounds 8 --count 500 --output target/http-fresh.json
```
