# Testing the Rust toolchain

Run from the repository root with Rust, Cargo, the host linker and Python 3 installed.

```sh
cargo test --locked --workspace
cargo build --locked --release -p ky
export CARGO_TARGET_DIR="$PWD/target"
python3 tests/rust_native/verify_legacy_cases.py target/release/ky
python3 tests/tooling/verify_type_contracts.py target/release/ky
python3 tests/tooling/verify_runtime_failures.py target/release/ky tests/runtime/failures
python3 tests/tooling/verify_installed_cli.py target/release/ky .
```

The language compatibility suite exercises 139 programs extracted from the previous compiler's tests. Their expected exit status, output and diagnostic codes were recorded from revision `fc361b3`. Two historical successes now require `KSEM1506`. They use an undeclared parent interface and a private field to implement a public interface. The recorded cases retain the original source and expected result alongside the current diagnostic. The CLI type-contract suite exercises the corrected positive examples. For a new comparison with an independently built reference compiler, pass the reference and candidate executables followed by `--reference-tree PATH`.

The Cargo suites cover native code generation, the external SDK, module loading, runtime operations and host integrations. The CLI verifiers cover installer checksums, project creation, local development servers, source diagnostics and editor overlays. Native-package CI builds and launches desktop examples and can run the Android lifecycle test on an emulator.

## Type contracts and deferred execution

Run `cargo test --locked -p kyna-sdk --features interactive --test checked_contracts`
for diagnostics, REPL behavior and native execution. The tests exercise
union boundaries, writable aliases, nullability, generic calls and classes,
deferred execution, integer overflow and enum coverage. Use
`ky check examples/language/typed_results.kyna` for a single CLI smoke test.

On Apple Silicon macOS, a debug CLI built with `--no-default-features`
and debug symbols disabled took a median of 4.12 ms over 12 consecutive
checks of that example. Each measurement includes a new CLI process and
file loading, with a warm filesystem cache. This is a local reference
measurement.

## WebAssembly

Run `cargo test -p ky --locked --test portable_wasm` with Node, the Rust
`wasm32-unknown-unknown` target and `rust-src` installed. The test skips
execution when those prerequisites are missing unless `KYNA_REQUIRE_WASM=1`, as in Linux CI. It checks exported functions,
state across calls, numeric widths, caught exceptions, scheduled tasks,
timer imports, UTF-8 and byte transfers, host calls and callbacks. See [WebAssembly builds](wasm.md).

On Apple Silicon macOS with rustc 1.98.1, a local build of the portable
values example exporting `verify` took 1.03 seconds with a prepared
`KYNA_WASM_SYSROOT` and 7.82 seconds with an isolated standard library
build. These are single wall-clock samples with warm dependencies. The
prepared path uses optimized code generation. Both modules returned true
in Node 24.
