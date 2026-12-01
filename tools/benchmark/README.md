# Benchmarks

Build the compiler with `cargo build --release --locked -p ky`. Run `python3 tools/benchmark/run_benchmark.py --json-output baseline.json` to measure CLI wall time and peak RSS. Workloads with same-name Rust companions compile their reference with rustc and require matching stdout. Use `--check` for checking latency. For repeated measurements use the same build configuration and machine, then pass `--baseline-report baseline.json`. The report compares workload and output fingerprints before computing timing changes.

The native application benchmark separates build time from startup and execution. Run the following from a graphical desktop or under Xvfb on Linux.

```sh
python3 tools/benchmark/run_native_benchmark.py --build build-benchmark \
    --ky target/release/ky --output native-baseline.json
```

It checks hull coordinates and the delivery of 1,000 timer callbacks, then records executable size, wall time and peak RSS. Use `--baseline native-baseline.json` on subsequent runs to compare timings.

Use `--ui-only` to run the timer workload and two real-window workloads with 16 and 256 rows. Each row contains a label, text field and button. The window tests report time from entering the desktop event loop through the first completed egui layout pass. This includes opening the window and initializing the renderer. The first layout pass is also timed on its own. GPU presentation is outside that measurement. The report also includes total process wall time and peak RSS where supported. CI runs the UI suite in Xvfb and uploads the samples as `native-ui-benchmarks`.

To compare native Kyna execution with optimized C++, run this in a full checkout with a C++17 compiler installed.

```sh
python3 tools/benchmark/compare_cpp.py --ky target/release/ky --output timings.json
```

The benchmark builds each pair once, alternates execution order and checks the expected output on every run. Timings include process startup and exclude compilation. The five historical C++ sources come from commit `fc361b3`. For a shallow checkout, supply their directory with `--cpp-dir`. The additional prime-counting workload takes a limit of one million at runtime and uses signed 64-bit arithmetic in both languages. Pass `--baseline-ky /path/to/earlier/ky` to time an earlier compiler’s output alongside both implementations. The JSON report includes all samples, medians, compiler versions and the Kyna/C++ time ratio. CI checks the outputs and uploads the timings. Run on the same idle machine for speed comparisons.

## Game simulation

Run the headless game workload with `python3 tools/benchmark/compare_cpp.py --game-only --output game-timings.json`. It runs 240 fixed simulation ticks at each of three sizes, from 1,024 to 32,768 actors. The two programs have the same deterministic initialization, wraparound movement and tile-occupancy collision counting. An actor that enters an occupied tile changes its horizontal speed. Each executable must print the expected checksum on every run.

For `N` actors, `G` tiles and `T` ticks, initialization takes O(N + G) time, simulation takes O(T × (N + G)) time, and state uses O(N + G) space. Counting pairs through each tile's occupancy avoids enumerating the O(N²) possible actor pairs. This benchmark covers a simulation loop and excludes rendering, asset loading, and input sampling.

By default each compiler builds its executable once. Pass `--build-rounds 6` to repeat fresh builds in rotating order. The report includes build samples and medians separately from execution timings, which include process startup. Divide the median run duration by 240 for the average wall-time cost per tick across the run. That figure includes a share of process startup and does not measure frame latency.
