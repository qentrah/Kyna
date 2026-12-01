# Benchmarks

Build the compiler with `cargo build --release --locked -p ky`. Run `python3 tools/benchmark/run_benchmark.py --json-output baseline.json` to measure CLI wall time and peak RSS. Workloads with same-name Rust companions compile their reference with rustc and require matching stdout. Use `--check` for checking latency. For repeated measurements use the same build configuration and machine, then pass `--baseline-report baseline.json`. The report compares workload and output fingerprints before computing timing changes.

The native application benchmark separates build time from startup and execution. Run the following from a graphical desktop or under Xvfb on Linux.

```sh
python3 tools/benchmark/run_native_benchmark.py --build build-benchmark \
    --ky target/release/ky --output native-baseline.json
```

It checks hull coordinates and the delivery of 1,000 timer callbacks, then records executable size, wall time and peak RSS. Use `--baseline native-baseline.json` on subsequent runs to compare timings.

To compare native Kyna execution with optimized C++, run this in a full checkout with a C++17 compiler installed.

```sh
python3 tools/benchmark/compare_cpp.py --ky target/release/ky --output timings.json
```

The benchmark builds each pair once, alternates execution order and checks the expected output on every run. Timings include process startup and exclude compilation. The five historical C++ sources come from commit `fc361b3`. For a shallow checkout, supply their directory with `--cpp-dir`. The additional prime-counting workload takes a limit of one million at runtime and uses signed 64-bit arithmetic in both languages. Pass `--baseline-ky /path/to/earlier/ky` to time an earlier compiler’s output alongside both implementations. The JSON report includes all samples, medians, compiler versions and the Kyna/C++ time ratio. CI checks the outputs and uploads the timings. Run on the same idle machine for speed comparisons.
