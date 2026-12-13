# Kyna issue and verification checklist

Snapshot on 12 December 2026. The initial GitHub inventory contained 18 open issues and 33 closed issues. The closed titles were reviewed for overlap. The checklist covers the original open work and one finding from this review. A checked box means local behavior was verified. GitHub status is unchanged.

## Isolated reviews on 13 December 2026

- **HTTP scheduler.** Twelve connected clients that sent no bytes blocked a health check for over one second on the previous eight-worker server. The revised host parks these sockets until readable. A [CLI regression test](../tests/tooling/verify_http_workers.py) covers progress and reuse. [Benchmark report](../tools/benchmark/http/README.md)
- **Garbage collector.** The collector now marks objects when adding them to its worklist. A regression test holds 4,096 references to the same cycle and checks that it survives until its last root disappears. The collector traces a shared route table once and preserves handler references held by an active dispatch snapshot. Dropping 100 servers whose handlers capture their server now leaves zero live nodes after collection, down from 1,200. The control also retained zero. [Reproduction and acceptance test](https://github.com/qentrah/Kyna/issues/115)
- **Compiler.** Exact function signature lookup uses a hash index while preserving first-seen IDs. The [initial run](../tools/benchmark/signatures-m4.json) showed a small slowdown for repeated aliases. The compiler now checks up to eight existing signatures before allocating a lookup key. In a new paired run, 2,048 repeated aliases took 7.55 ms versus 7.87 ms previously and distinct aliases took 8.28 versus 8.35 ms. At 1,024 aliases, repeated and distinct checks were 0.02 and 0.10 ms slower respectively. Eight alternating release CLI runs on Apple M4 include startup. Run `python3 tools/benchmark/check_signatures.py --baseline /path/to/previous/ky` after building the release CLI. [Samples](../tools/benchmark/signatures-optimized-m4.json) · [Signature indexing](https://github.com/qentrah/Kyna/issues/116)
- **Runtime.** Streaming handlers can use `req.readSummary()` to count bytes and sum unsigned byte values in a fixed buffer. On a 1 MiB upload, cumulative Rust allocation during the read fell from 34,620,000 bytes with `readChunk()` to 736 bytes. Peak live growth fell from 281,808 to 688 bytes. Applications needing individual byte values can still use the array reader. [Measurement method](networking.md#http-server-workers-and-streaming) · [Bulk byte handling](https://github.com/qentrah/Kyna/issues/117)
- **HTTP CPU.** Common buffered requests now skip a duplicate header map, and writable sockets on Apple and Linux avoid a timeout syscall per response. With eight persistent clients and 2,000 timed requests, CPU fell 19.3% for health and 14.2% for echo versus the previous build. Rust Hyper still used less CPU. Eight-client fresh echo CPU rose 2.9%. [Comparison](../tools/benchmark/http/README.md) · [Profiling](https://github.com/qentrah/Kyna/issues/118)

## Locally verified

- [x] [#59 SQLite](https://github.com/qentrah/Kyna/issues/59) — parameterized file queries, transaction results, failed batch rollback, reopening from the SDK, four readers and structured errors. See [database examples](database.md).
- [x] [#61 Connection reuse](https://github.com/qentrah/Kyna/issues/61) — per-thread transport pool, independent deadlines, request headers and response bounds. The loopback test counts accepted connections.
- [x] [#62 Static directories](https://github.com/qentrah/Kyna/issues/62) — explicit startup snapshot, HTML index, JavaScript, CSS, binary image, missing paths and HEAD. Verified on macOS. Cross-platform CI results are pending.
- [x] [#63 Repeated cookies](https://github.com/qentrah/Kyna/issues/63) — two Set-Cookie lines with independent attributes verified over HTTP. See [networking](networking.md).
- [x] [#64 Type hovers](https://github.com/qentrah/Kyna/issues/64) — existing compiler and extension integration rechecked. Missing CLI now fails the integration test.
- [x] [#74 Matched layouts](https://github.com/qentrah/Kyna/issues/74) — one and nine physical files per language, 256 functions, output 36, rejected boolean and first versus repeat checks. Go is excluded until a comparable checking operation is specified.
- [x] [#75 Unpaired oracle](https://github.com/qentrah/Kyna/issues/75) — seven checked-in output files and five Rust pairs. Missing or incorrect references fail the runner.
- [x] [#76 Geometry](https://github.com/qentrah/Kyna/issues/76) — native Kyna and Rust call the same predicate with checked sums. Session initialization is separate. No GUI timings are compared.
- [x] [#77 REPL imports](https://github.com/qentrah/Kyna/issues/77) — existing project-aware session tests cover error recovery, private exports and one-time initialization.
- [x] [#80 HTTP collection panic](https://github.com/qentrah/Kyna/issues/80) — allocate response closures and request parameters before mutably borrowing object fields. Recheck sustained forwarding and repeated interactive calls.

## Still open or partially addressed

- [ ] [#60 Scheduling](https://github.com/qentrah/Kyna/issues/60) — native workers use isolated runtimes. A gated upload verifies concurrent health responses. Shared-state callbacks still run serially per worker.
- [ ] [#66 Proxy performance](https://github.com/qentrah/Kyna/issues/66) — local and forwarded routes now have CPU, throughput and latency samples. Route snapshots share a reference until registration changes. Isolate that change in an additional paired server run.
- [ ] [#67 Concurrent comparison](https://github.com/qentrah/Kyna/issues/67) — [Matched Go and Rust runs](../tools/benchmark/http/README.md) cover fresh and persistent connections. Proxy workloads and server CPU comparisons remain.
- [ ] [#68 Provenance](https://github.com/qentrah/Kyna/issues/68) — the HTTP reports capture dirty state and executable hashes. Reproduce from a clean committed revision before publishing. The referenced historical HTTP comparison is absent from this checkout.
- [ ] [#70 Prepared validators](https://github.com/qentrah/Kyna/issues/70) and [#71 Typed decode](https://github.com/qentrah/Kyna/issues/71) — the issues refer to a different schema-enabled build. Here, checking `json.decode("{}", {});` reports an unknown namespace member. Integrate the underlying decoder before testing prepared schemas and success types.
- [ ] [#72 Build time](https://github.com/qentrah/Kyna/issues/72) — [earlier measurements](performance/zig-apple-m4.md) cover cache and toolchain costs. More detailed process-level attribution remains.
- [ ] [#73 Phase dashboard](https://github.com/qentrah/Kyna/issues/73) — geometry/v1 records first launch, repeat launches and in-process kernels separately. The requested historical dashboard is absent locally.
- [ ] [#78 Incremental HTTP reading](https://github.com/qentrah/Kyna/issues/78) — [Streaming POST](networking.md#http-server-workers-and-streaming) supports bounded byte reads and client disconnects. Explicit handler cancellation remains open.

## Before accepting a calculation change

- [ ] Verify normal values, both signs, zero, overflow, division and remainder by zero, and the original diagnostic span after a caught failure.
- [ ] Check equivalent native and interactive behavior. Keep checked arithmetic enabled.
- [ ] Verify an independent checksum on every run, including warmups. Refuse to seed a baseline without a reference.
- [ ] Keep source, inputs and compiler settings fixed. Rotate execution order. Record startup separately from the kernel and measure at multiple input sizes.
- [ ] Retain samples and the toolchain identity. Report losses as well as wins. Remove a slower experiment.
- [ ] Run formatting, workspace tests, strict Clippy, tooling discovery, the source-built editor integration and the external SDK consumer. Check platform-specific behavior before release.

See [measurement details](performance/review-m4/README.md), [benchmark commands](../tools/benchmark/README.md#issue-review-workloads) and the [contributor guide](../CONTRIBUTING.md).
