# Benchmarks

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

## Zig comparison

Use Zig 0.15.2 and a release build of the CLI. Pass `--baseline-ky` with a saved earlier release executable for a paired Kyna comparison. On the measured Mac, Zig needed `--zig-target aarch64-macos.15.0` to link against the installed SDK. Omit this override on other platforms.

```sh
cargo build --release --locked -p ky
python3 tools/benchmark/compare_zig.py --build-rounds 6 --rounds 18 --output zig-results.json
```

The suite checks trial division up to one million, four million integer appends followed by a sum, and a 240-frame simulation with 1,024, 8,192 and 32,768 actors. The largest simulation is the primary timing. The other two sizes appear in `smaller_inputs`. The programs accept sizes at runtime and the harness verifies each output against a known result.

Each workload gets separate empty runtime and Zig global caches. The first build includes cache setup. Subsequent builds use a different source and output path each round and keep the toolchain cache. The runner rotates compiler order, checks every executable, and records check-only latency separately. Runtime samples include process startup and exclude compilation. They follow two warmups per executable. The JSON diagnostic run uses a smaller prime limit and measures Kyna tracing separately.

See the [Apple M4 measurements](../../docs/performance/zig-apple-m4.md) and [raw samples](../../docs/performance/zig-apple-m4.json).

## Precompiled Kyna runtime

Standalone builds reuse a statically linked runtime library by default. Set `KYNA_PRECOMPILE_RUNTIME=0` for a one-off build that compiles the runtime inline, or `1` to require the cache and surface cache errors. Automatic mode falls back to an inline build if the cache is unavailable. The first build prepares the library for the current Rust toolchain. Subsequent fresh executables can reuse it. Programs that use GUI, science, or service crates continue through their regular Cargo build. Keep the cache private to the build user because it contains linkable code.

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

## Platform and calculation reports

Run from the repository root with Python 3.10+, Cargo, Rust, Zig 0.15.2 and local PostgreSQL tools (`initdb`, `pg_ctl`, `postgres`) on PATH. Use an unprivileged Unix account. The generated Rust consumer uses Cargo offline after the workspace release build. For the measured Apple M4 run, set `ZIG_TARGET=aarch64-macos.15.0`. Omit the override on other targets. Set `ZIG` to the executable path if needed.

```sh
tools/benchmark/run_platform.sh
```

The default output directory is `build-benchmark/platform`. An optional first argument selects another directory. The script runs three harnesses in sequence. See the [two reports and raw samples](../../docs/performance/platform-m4/README.md).

- `platform.json` records one empty runtime-cache build, then nine timed samples per task after a warmup. CLI operations start a process. The external Rust consumer measures batches of 1,000 valid and 1,000 invalid SDK checks. Its own compilation is excluded. The runtime error case checks the failing operator and the three ordered frames.
- PostgreSQL uses a temporary cluster, a private Unix socket with TCP disabled and a parameterized SELECT per connection. No user database is needed. The HTTP case generates a Kyna backend, including logging middleware. It uses serial loopback requests with fresh connections. The chunked echo sends 16 distinct 16 KiB chunks per request and verifies every response byte. Count only uploaded bytes in the rate. Kyna buffers each body before dispatch. [Issue #78](https://github.com/qentrah/Kyna/issues/78) covers incremental request reads. A separate streaming test reads 50,000 numbered lines from a native Kyna process through a pipe and checks their order in Python.
- The security checks cover valid and modified HMAC inputs, bound SQL text, and rejection of a declared request body above 1 MiB. They test specific contracts. They cannot establish general security. Server and database setup are excluded from timings.
- `calculations.json` measures four integer expressions in Kyna, Rust and Zig with 20 million iterations each. The Python reference computes the checksum outside the timed loop. Rotate language order over 12 samples after one warmup. Divide the iteration count by median elapsed seconds. Divide again by one million or one billion for the displayed units. The results include control flow, checksum work and startup.
- `native.json` uses the Zig comparison above for three end-to-end programs. The independent sieve counts remainder expressions for prime testing. Those operands and dependencies differ from the arithmetic loop.

The Python harnesses own timing, checks and fixture cleanup. Kyna owns the benchmark programs, handlers and query calls. Rust supplies the external SDK consumer, native code generation, HTTP transport, cryptography and PostgreSQL driver. The comparison programs use Rust and Zig directly.

## Issue review workloads

Unpaired CLI fixtures require a same-stem `.expected` file. For instance, `startup.expected` contains `42`. The runner checks the initial output and every timed execution, including warmups. An unknown fixture without a reference exits with an error. Check-only samples use a separate untimed execution to verify the answer.

Use a release CLI, Python 3.10+ and an earlier release binary for paired timings. The proxy harness uses POSIX wait4 to measure the native server's CPU usage. Run each command separately from the repository root.

```sh
cargo build --release --locked -p ky
python3 tools/benchmark/check_layouts.py --output layouts.json
python3 tools/benchmark/geometry/measure.py --baseline /path/to/old/ky --output geometry.json
python3 tools/benchmark/arithmetic/compare_builds.py /path/to/old/ky target/release/ky --output arithmetic.json
python3 tests/tooling/verify_http_pool.py target/release/ky --baseline /path/to/old/ky --output http.json
python3 tools/benchmark/platform/proxy.py --output proxy.json
```

The layout harness always launches a new CLI. It generates 256 functions across one or nine physical files. Kyna checks source and Rust writes metadata. Both execute the correct program and reject an invalid argument. The first invocation in each fresh directory is recorded separately from six more checks.

Geometry uses a small external Cargo consumer to call the underlying orientation predicate. It times first launch, later launches, in-process loops and a separate batch of fresh SDK sessions. Both native programs use the same five-point cycle. Kyna pays for array access, scalar conversion and dispatch. Rust calls the typed function directly.

The HTTP client test counts upstream TCP connections and checks that credentials and cookies do not cross requests. The server control sends fixed two-byte and 128 KiB replies locally or via a warm upstream. Each case starts the same server executable with one or four clients, three warmups and 300 fresh inbound connections. CPU includes startup and warmups. A separate delayed upstream case measures whether health finishes before a 100 ms hold is released. See [measurements and caveats](../../docs/performance/review-m4/README.md).

## Paired runtime comparison

Save the baseline release CLI before making changes. Build the candidate with `cargo build --release --locked -p ky --bin ky`. On Unix with Python 3.10+, Go and local PostgreSQL tools, run the following from the repository root.

```sh
python3 tools/benchmark/platform/compare_runtime.py --baseline /path/to/previous/ky --output target/runtime.json
```

The runner builds both sets of native executables before timing them. It alternates process order, checks saved tasks and checksums, starts a disposable PostgreSQL cluster, and validates HTTP replies with the Go client. [Apple M4 results and limitations](../../docs/performance/runtime-m4/README.md)
