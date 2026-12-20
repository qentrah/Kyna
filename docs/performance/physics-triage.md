# Physics and runtime issue review

Reviewed the 30 open reports against main at 5dc48a5 and the local performance branch. No report was closed solely on the strength of a local change.

- [#93](https://github.com/qentrah/Kyna/issues/93) was found by testing nearly parallel collision segments. Subtraction of rounded products yielded zero. The science library now uses adaptive signed areas to interpolate the crossing. The [matched benchmark](../../tools/benchmark/geometry/README.md) covers [#76](https://github.com/qentrah/Kyna/issues/76).
- [#80](https://github.com/qentrah/Kyna/issues/80) reproduced when a varying number of allocations moved automatic collection into HTTP object construction. Allocate response methods and route fields before borrowing the map. Run `python3 -B tests/tooling/verify_http_gc.py target/debug/ky` on Unix. The test checks 20 warmups and 4096 forwarded replies against a loopback upstream.
- [#75](https://github.com/qentrah/Kyna/issues/75) allowed a deterministic wrong answer to seed a baseline. Unpaired workloads now require a sibling .expected file. Paired workloads use Rust. Run `python3 tests/tooling/test_benchmark_comparison.py` and `python3 tools/benchmark/run_benchmark.py --ky target/debug/ky --warmups 0 --reps 1`.
- #82–#92 have local changes for slices, queues, deduplication, WebAssembly, arrays, interfaces, parser boundaries, record checking and diagnostics. Check availability on main before closing.
- #59, #60, #62, #63, #66, #67, #68 and #78 retain distinct database, HTTP behavior, scheduling and measurement requirements. The collection fix does not resolve them.
- #64, #70, #71, #77 and #79 concern editor queries, schema reuse and typing, REPL imports and renderer APIs. Standalone app workarounds do not satisfy these contracts.
- #72, #73 and #74 concern fresh builds, dashboard launch phases and module parity. Separating timings in the geometry harness addresses only its own workload.
