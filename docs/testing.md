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
