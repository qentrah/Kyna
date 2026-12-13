# Benchmark inventory

See the [integrated compiler measurements](../../docs/performance/compiler-integration-m4.md) for a release build with all four changes applied. The individual reports below retain their original compiler revisions.

| Question | Runner or report | Language coverage and limits |
|---|---|---|
| How much do checked global array accesses cost? | [Wave grid](waves/README.md) | Standalone Kyna Wasm, alternating builds with an independent JavaScript reference. |
| How expensive is a checked orientation call? | [Geometry measurements](geometry/README.md) | Native Kyna and direct Rust, process startup measured separately. |
| Which stages did my local edit affect? | [Local runner](local/README.md) | Kyna type-heavy check, prime build and execution, interactive arithmetic, headless GUI, science and service probes. |
| What do check, build and launch cost on the same machine? | [Phase comparison](phases/REPORT.md) | Kyna and Rust checking; Kyna, Rust and Go building and launching the prime counter. |
| Did a compiler update change CLI time or memory? | [CLI runner](run_benchmark.py) | Startup, loops, primes, dispatch, closures, callbacks, collections, Unicode, objects, imports and type contracts. Rust companions exist for a subset. Legacy ratios include compilation on the Kyna side. |
| Are native results correct across implementations? | [Native comparison](compare_cpp.py) | Historical C++ sources and expected outputs for selected programs. Includes prime counting and precompiled-runtime comparisons. |
| Is the desktop application responsive? | [Native apps](run_native_benchmark.py) | Kyna geometry, timers and first GUI layout. Independent foreign-language UI reference remains open. |
| How fast is a game simulation tick? | [Game samples](../../docs/performance/game-apple-m4.json) | Kyna, Rust, C++, Lua. Fixed ticks with increasing actor counts and verified checksums. |
| What do arithmetic loops cost? | [Operator samples](../../docs/performance/integer-arithmetic-apple-m4.json) and [trial division](../../docs/performance/integer-remainder-apple-m4.json) | Kyna, Rust and Lua. Trial division also includes a separately collected C++ reference. |
| Which phase rejects invalid programs? | [Diagnostics](compare_diagnostics.py) | Kyna, Rust and Lua. Rejection phase and diagnostic markers, distinct from speed. |
| How fast is a small persistent app? | [To-do suite](todo/measure.py) and [samples](todo/results.json) | Kyna, Rust, C++, Python and JavaScript. Includes startup and synchronous JSON persistence. |
| How does Kyna perform on published numerical kernels? | [Spectral norm, n-body and fannkuch](programs/published) | Kyna runs locally. Published C++ rows use other hardware and sometimes other input sizes. |
| Do HTTP response conversion and scheduling affect wire time? | [Native proxy and mock runs](http_compare/README.md) | Kyna, Rust and Go with one or three clients. [Slow handler blocking](https://github.com/qentrah/Kyna/issues/60) remains. |
| Can Kyna read an upload before it finishes? | [Incremental uploads](uploads/README.md) | Native Kyna checksums, Python loopback client and a first-chunk progress gate. |
| How expensive is repeated JSON validation? | [Prepared schemas](json_validator/README.md) | Native Kyna timing and Rust service allocation counts. |
| How much work belongs to the renderer? | [Headless orbit](scene/README.md) | Kyna Wasm scene construction and checked copies timed separately from Node ray casting. |
| How does splitting 256 functions across nine files change checking? | [Matched layouts](check_layouts.py) | Kyna and Rust, one and nine files, matching output and a deliberate type error. |
| What did earlier compiler milestones measure? | [Performance archive](../../docs/performance) | Bytecode, safety, native workload, type-heavy and first-assignment checkpoints with their original build and cache conditions. |

## Reading the existing results

Each row below is one archived workload on its own terms. Times are median milliseconds. Use comparisons within a row.

| Workload | Kyna | Rust | C++ | Lua | Python | JavaScript |
|---|---:|---:|---:|---:|---:|---:|
| [Game, 32,768 actors](../../docs/performance/game-apple-m4.json) | 30.33 | 31.31 | 30.00 | 332.36 | — | — |
| [Integer addition loop](../../docs/performance/integer-arithmetic-apple-m4.json) | 18.71 | 16.21 | — | 102.76 | — | — |
| [Trial division, one million](../../docs/performance/integer-remainder-apple-m4.json) | 60.61 | 66.38 | 48.68¹ | 432.74 | — | — |
| [Persist 12 tasks](todo/results.json) | 4.72 | 3.51 | 3.33 | — | 20.83 | 25.68 |

¹ The C++ trial-division sample is from a separate run. The values in this table are historical. The fresh checking, build and launch experiment is documented in the [phase report](phases/REPORT.md).

### Matched module layouts

Run `python3 tools/benchmark/check_layouts.py --ky target/debug/ky --output target/layouts.json` for [#74](https://github.com/qentrah/Kyna/issues/74). Each variant defines 256 functions in one or nine files. Each must print 36 and reject the same boolean argument. The first and six repeated invocations each launch a fresh process. OS caches can persist. Rust writes metadata while Kyna checks without an output file. Go is excluded pending a comparable check operation.

See [JSON validation](json_validator/README.md) for prepared versus one-shot timing and service allocation counts. The [HTTP comparison](http_compare/README.md) includes local and forwarded responses, concurrency and independent gate probes.
