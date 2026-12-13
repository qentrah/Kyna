# Benchmarks

For every pull request, [compare the full suite against the target branch](pr/README.md) and publish the charts and raw results.

Build the compiler with `cargo build --release --locked -p ky`. Run `python3 tools/benchmark/run_benchmark.py --json-output baseline.json` to measure CLI wall time and peak RSS. Workloads with same-name Rust companions compile their reference with rustc and require matching stdout. The legacy CLI ratio compares Kyna build-and-run time with execution of a prebuilt Rust executable. Use the game harness for separate native build and executable-only runtime comparisons. Use `--check` for checking latency. For repeated measurements use the same build configuration and machine, then pass `--baseline-report baseline.json`. The report compares workload and output fingerprints before computing timing changes.

The native application benchmark separates build time from startup and execution. Run the following from a graphical desktop or under Xvfb on Linux.

```sh
python3 tools/benchmark/run_native_benchmark.py --build build-benchmark \
    --ky target/release/ky --output native-baseline.json
```

It checks hull coordinates and the delivery of 1,000 timer callbacks, then records executable size, wall time and peak RSS. Use `--baseline native-baseline.json` on subsequent runs to compare timings.

Use `--ui-only` to run the timer workload and two real-window workloads with 16 and 256 rows. Each row contains a label, text field and button. The window tests report time from entering the desktop event loop through the first completed egui layout pass. This includes opening the window and initializing the renderer. The first layout pass is also timed on its own. GPU presentation is outside that measurement. The report also includes total process wall time and peak RSS where supported. CI runs the UI suite in Xvfb and uploads the samples as `native-ui-benchmarks`.

To check native Kyna timings against the saved outputs, run this from the checkout.

```sh
python3 tools/benchmark/compare_cpp.py --ky target/release/ky --output timings.json
```

The benchmark builds Kyna once per program and checks the expected output on every run. When supplied a second executable, it alternates execution order. Timings include process startup and exclude compilation. For explicit reference regeneration, `--build-cpp` enables C++ compilation. Its five historical sources come from commit `fc361b3`. In a shallow checkout, point `--cpp-dir` to that directory. The additional prime-counting workload takes a limit of one million at runtime and uses signed 64-bit arithmetic in both languages. Pass `--baseline-ky /path/to/earlier/ky` to time an earlier compiler’s output alongside both implementations. The JSON report includes all samples, medians, compiler versions and the Kyna/C++ time ratio. CI checks the outputs and uploads the timings. Run on the same idle machine for speed comparisons.

## To-do app workload

Run `python3 tools/benchmark/todo/measure.py --ky target/debug/ky --output todo-results.json` from the repository root. The runner requires Kyna, Rust with Cargo, a C++17 compiler with Boost.JSON headers, Python 3, and Node.js. If Boost is outside the compiler’s include path, pass `--boost-include /path/to/include` (for example, `/opt/homebrew/include`). Rust uses a Cargo release build with serde_json. C++ uses Boost.JSON compiled into the executable with `-O3 -DNDEBUG`. Each program adds numbered tasks, completes every second task starting at index zero, reopens every sixth task, and reloads the saved list. Each implementation writes the whole list as compact JSON after every change.

Timings include process startup, synchronous local file writes, reload, and output. Compilation, GUI rendering, and user input are outside the measurement. Each timed process starts in a fresh directory, and the runner checks every saved and returned task against the expected list. It discards one warm-up per language and size, then rotates language order across ten measured rounds. The recorded samples are in [todo/results.json](todo/results.json).

## Game simulation

Run the headless game workload with `python3 tools/benchmark/compare_cpp.py --game-only --output game-timings.json`. It runs 240 fixed simulation ticks at each of three sizes, from 1,024 to 32,768 actors. The two programs have the same deterministic initialization, wraparound movement and tile-occupancy collision counting. An actor that enters an occupied tile changes its horizontal speed. Each executable must print the expected checksum on every run.

For `N` actors, `G` tiles and `T` ticks, initialization takes O(N + G) time, simulation takes O(T × (N + G)) time, and state uses O(N + G) space. Counting pairs through each tile's occupancy avoids enumerating the O(N²) possible actor pairs. This benchmark covers a simulation loop and excludes rendering, asset loading, and input sampling.

By default each compiler builds its executable once. Pass `--build-rounds 6` to repeat fresh builds in rotating order. The report includes build samples and medians separately from execution timings, which include process startup. Divide the median run duration by 240 for the average wall-time cost per tick across the run. That figure includes a share of process startup and does not measure frame latency.

## Using existing C++ measurements

Use an existing game binary for same-machine timing. This mode never invokes a C++ compiler.

```sh
python3 tools/benchmark/compare_cpp.py --game-only \
    --cpp-executable build-benchmark/game/cpp --build-rounds 6 --output game-timings.json
```

The report records the binary fingerprint, verifies both executables against the expected checksum, and records fresh build times only for Kyna. It includes the median ratio of Kyna to C++ durations paired by round and a bootstrap interval. Ratios below 1 favor Kyna. An interval that crosses 1 leaves the direction unresolved within the run. CI uses `--kyna-only` to check the saved expected outputs without compiling C++.

Use `--published-spectral` for the Benchmarks Game spectral-norm workload. This mode verifies the output to nine decimal places at N=100 and N=5,500. It includes a small catalog of [published C++ results](https://benchmarksgame-team.pages.debian.net/benchmarksgame/measurements/gpp.html) with their input sizes and build times. The published results were collected on Intel x86-64 Linux. Compare them directly only with results taken under comparable hardware and measurement conditions. See the suite's [measurement methodology](https://benchmarksgame-team.pages.debian.net/benchmarksgame/how-programs-are-measured.html).

## Precompiled Kyna runtime

Standalone builds automatically reuse a statically linked runtime after checking its SHA-256 digest. If the cache is unavailable, they compile from source. Set `KYNA_PRECOMPILE_RUNTIME=1` to require caching or `0` to disable it. The first build prepares the library for the current Rust toolchain. Subsequent fresh executables can reuse it. Programs that use GUI, science, or service crates continue through their regular Cargo build. Keep the cache private to the build user because it contains linkable code.

Pass `--compare-precompiled` to the benchmark runner to measure both Kyna build paths. The benchmark uses a new cache, reports the first build including runtime precompilation separately, and compares subsequent fresh app builds in rotating order. Either path can be timed alongside an existing C++ executable without recompiling C++.

Pass `--baseline-ky /path/to/older/ky` with `--compare-precompiled` to measure both versions with isolated runtime caches. Use `--cold-build-rounds 5` for repeated empty-cache builds. The JSON records individual cold samples and medians separately from warm build times. When both compiler versions are available, the report includes paired current-to-baseline runtime and build ratios for each shared profile. Ratios below 1 favor the current compiler. Each workload also records the source and executable SHA-256 fingerprints. Match the source fingerprints before attributing a difference across reports to the compiler.

### Published n-body workload

Run the five-body simulation with verified energy output at 1,000 and 5,000,000 steps.

```sh
python3 tools/benchmark/compare_cpp.py --published-nbody --compare-precompiled --rounds 8 --output build-benchmark/nbody.json
```

The 1,000-step output comes from the [Benchmarks Game reference](https://benchmarksgame-team.pages.debian.net/benchmarksgame/download/nbody-output.txt). The 5,000,000-step expectation was recorded from Kyna's boxed implementation. The report includes published C++ timings from a separate machine. Pass `--nbody-full` to include the published 50,000,000-step input. The runner verifies both output lines using the previously recorded scalar Kyna result.

### Published fannkuch-redux workload

```sh
python3 tools/benchmark/compare_cpp.py --published-fannkuch --compare-precompiled --rounds 8 --output build-benchmark/fannkuch.json
```

The harness checks the [published output for N = 7](https://benchmarksgame-team.pages.debian.net/benchmarksgame/download/fannkuchredux-output.txt) and the recorded scalar Kyna output for N = 10. The saved C++ timing uses N = 12 on the Benchmarks Game host. Pass `--fannkuch-full` to also check and time N = 12 using the earlier scalar Kyna output. Try `--rounds 2 --warmups 0` for a quick initial measurement, since each full run takes much longer than N = 10.

## Rust, C++, and Lua on the game workload

```sh
python3 tools/benchmark/compare_cpp.py --game-only --compare-rust \
  --cpp-executable build-benchmark/game/cpp --lua /path/to/lua --luac /path/to/luac \
  --compare-precompiled --build-rounds 6 --rounds 24 --output build-benchmark/game-languages.json
python3 tools/benchmark/compare_diagnostics.py --lua /path/to/lua \
  --output build-benchmark/language-diagnostics.json
```

The game report separates Kyna `check` and Rust metadata compilation from optimized native builds and executable runtime. Lua uses Lua 5.3 or 5.4. With `--luac`, its build produces bytecode and the runtime measurement includes interpreter startup. The C++ executable is reused, so the report has no C++ build time. The diagnostics report records expected and observed rejection phases per case. C++ diagnostic coverage requires saved diagnostic runs.

## Direct integer arithmetic

The arithmetic runner measures addition, subtraction, multiplication, and remainder in separate loops. It fills the same operator into a Kyna, Rust, or Lua source template, builds the native programs before timing, and passes the iteration count and seed at runtime. The previous checksum selects the next right operand. Each iteration counts one evaluation of the designated expression. Operand preparation, the checksum, loop control, and process startup contribute to elapsed time.

```sh
cargo build --release --locked -p ky
python3 tools/benchmark/arithmetic/measure.py --ky target/release/ky \
  --lua /path/to/lua --output build-benchmark/integer-arithmetic.json
```

Use 64-bit Lua 5.3 or 5.4. The default run checks each program against a Python reference, rotates language order, and records six samples after one warmup per operator and language. The C++ results available for this repository cover the separate trial-division workload below.

## Integer remainder operations

This benchmark counts primes through 1,000,000 by testing every trial divisor from two upward. One operation is one evaluation of the integer remainder expression `n % d`. For a composite integer the final divisor tested is its smallest prime factor. For a prime the final possible divisor is the integer square root. An independent sieve counts 67,740,404 evaluations outside the timed runs, and each executable must print 78,498 primes.

```sh
cargo build --release --locked -p ky
python3 tools/benchmark/compare_remainders.py \
  --lua /path/to/lua \
  --cpp-report docs/performance/integer-remainder-apple-m4.json \
  --output build-benchmark/remainders.json
```

Use a 64-bit Lua 5.3 or 5.4 interpreter. The runner builds Kyna and Rust once, warms up each program, rotates execution order, and records individual wall times and their median. Loop control, comparisons, and process startup contribute to the elapsed time. The rate is the known number of source-level remainder evaluations divided by the median elapsed seconds.

The checked-in C++ row comes from a separate Apple M4 run using Apple Clang with `-O2`. Passing `--cpp-report` preserves those samples and their provenance on every machine. For a fresh comparison on the current machine, pass `--cpp-executable /path/to/prime-limit-cpp` with an existing executable of [the matching C++ source](programs/native/prime_limit.cpp).

## Choosing a benchmark

Use the [suite inventory and language coverage](INVENTORY.md) to choose a comparison. Run `make bench` for local change detection or `make bench-compare` for the Kyna, Rust and Go phase comparison. See the [local workflow](local/README.md) and [cross-language measurements](phases/REPORT.md).

## Native HTTP forwarding

[Compare Kyna, Rust and Go on two buffered loopback workloads](http_compare/README.md).

## Typed arrays and type checking

[Compare two compiler builds](../../docs/performance/typed-arrays-m4.md) using
`typed_arrays/compare.mjs`. The driver checks the native and WebAssembly sums
before recording times, and covers repeated and unique layouts separately.

## WebAssembly scenes

[Build and verify headless scenes](scene/README.md) with the optional Kyna camera and box module. The grid benchmark compares typed and scalar construction for 16, 128 and 512 boxes. It times the Wasm export and copy separately from rasterization.
