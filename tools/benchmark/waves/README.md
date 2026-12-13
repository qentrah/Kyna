# Checked global arrays in WebAssembly

[Issue #95](https://github.com/qentrah/Kyna/issues/95) reported repeated slot lookups in water simulation loops. Kyna now keeps a lazy array handle within eligible loops. It still checks each index and element. Loops with calls that might replace a global keep the original behavior. On older compilers a typed helper can receive the two arrays once per step.

Build the same Kyna file with the baseline CLI (57234c1) and the candidate CLI. Set BEFORE and AFTER to the two executable paths. Install the Rust wasm32-unknown-unknown target and Node first.

```sh
build_grid() {
    "$1" build tools/benchmark/waves/grid.ky --target wasm32-unknown-unknown \
        --export reset --export step --export height --export velocity -o "$2"
}
build_grid "$BEFORE" before.wasm
build_grid "$AFTER" after.wasm
node tools/benchmark/waves/compare.mjs before.wasm after.wasm
```

The Kyna kernel reproduces the flattened index range 100 through 9700 on a 99 × 99 grid. Row edges wrap into the next row in this synthetic workload. It measures checked array access and arithmetic, excluding rendering and initialization. Node rejects imports, alternates module order, discards one warmup per module and records ten 360-step runs. After each run it checks all 9,801 heights and velocities against a separate JavaScript calculation.

On one Apple M4 with Node 24.17.0 the median fell from 376,182 to 78,386 ns per step (4.80× speedup). [Raw timings and module hashes](m4.json) describe this workload only.

### Copying grid data into a renderer

```sh
target/debug/ky build tools/benchmark/waves/grid.ky --target wasm32-unknown-unknown --export snapshot --export reset --export step --export height -o target/snapshot.wasm
node tools/benchmark/waves/transfer.mjs target/snapshot.wasm
```

The test alternates 100 copies per batch, discards one warmup and compares all 9,801 values after each batch. Both paths fill a host-owned Float64Array. The scalar control uses precomputed BigInt indices. The [Apple M4 samples](transfer-m4.json) gave median times of 57,066 ns for scalar reads and 13,886 ns for a checked snapshot. Simulation, reset, memory growth and drawing are outside the timed region.
