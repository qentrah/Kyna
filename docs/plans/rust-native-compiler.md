# Rust migration and native compiler plan

**Release goal.** A developer can build a Kyna application with `ky build` or the Rust SDK and run the resulting native executable on a supported machine without installing Kyna or Rust. The migration release retires the C++ embedding SDK. Existing Kyna programs, diagnostics, and project workflows provide the behavioral baseline.

## Architecture and types

Start with four Cargo crates. The CLI owns arguments, project discovery, and terminal output. It calls the same public `kyna-sdk` API as an external Rust client. The SDK delegates compilation to `kyna-compiler`. Generated programs link the services they use from `kyna-runtime`, which owns managed values, collection, and host operations.

Keep lexing, parsing, name resolution, type checking, MIR verification, and code generation as modules inside the compiler crate. Resolve names to distinct symbol and type IDs. Model syntax and instructions with Rust enums. Carry source spans into typed MIR and verify operand types, calls, and control flow before object emission. Emit specialized instructions where types are known and runtime dispatch where Kyna permits dynamic values. Keep target-specific details behind the object-emission interface.

## Milestones

1. **Record the baseline.** Build C++ revision `fc361b3`, run CTest, and inventory language features, commands, and SDK consumers. Record existing failures. Build a comparison runner covering stdout, stderr, exit status, diagnostic spans, and observable effects. Assign each gap a fixture and milestone. Use the [execution inventory](../bytecode-milestone.md) to seed the list.
2. **Deliver a native executable on macOS arm64.** Compile a program that reads an integer argument, calls a typed function, and prints the result. Use the same compiler path from the CLI and a separate Rust SDK client. Verify both executables on a clean target with several inputs, inspect their dependencies, and test a compile-time type error. Measure candidate backends on representative workloads before committing to a backend. Record link requirements and distribution cost.
3. **Complete the compiler front end.** Port parsing, resolution, types, module loading, and diagnostics. Exercise source files and stdin, Unicode spans, imports, stale caches, and invalid projects. Check inspection output and the editor's JSON diagnostic contract against the reference.
4. **Complete native execution.** Port control flow, closures, classes, collections, exceptions, callbacks, and module initialization. Exercise numeric edge cases, reference identity, GC during nested callbacks, and exception cleanup. Compare native output with C++ execution. Include a failure after a file write and verify that the write happens once. During development, reject unsupported constructs with a source diagnostic.
5. **Deliver the Rust SDK and libraries.** Exercise checking, building, and embedding from an external Cargo project. Map existing GUI, geometry, ML, database, and Android integrations to Rust replacements or explicit retirement decisions. Decide how separately distributed extensions load before promising a binary plugin contract. Publish the C++ SDK removal and consumer migration guide.
6. **Complete tooling and deployment.** Port project commands, formatting, inspection, and persistent REPL sessions. Test declarations across submissions and verify that earlier effects execute once. Build a project with assets and runtime libraries, move the output, and launch it outside the project directory. Verify editor, installer, and checksum workflows.
7. **Switch releases by target.** Build and run on macOS arm64/x64, Linux arm64/x64, and Windows x64. Test Android packaging and execution separately. Rehearse rollback with an existing project and its generated caches. Promote the Rust toolchain once compatibility, install, and performance checks pass for the release targets.

## Performance criteria

Starting at milestone 2, record parsing, checking, lowering, object emission, linking, and total build time. Measure executable startup separately from sustained execution. Track peak compiler and program memory, executable size, and total deployed size. Use a small file, a multi-module project, and workloads covering arithmetic, closures, and collections. Record target, build flags, inputs, warmups, and repeated samples on equivalent runners. Use the [benchmark harness](../../tools/benchmark/README.md) where applicable.

Establish native build budgets from the first native prototype because the current project builder stages an interpreter and source. Use the pinned C++ implementation for language behavior and comparative execution measurements. Set regression thresholds from measured runner variation before using them as release gates.

## Running the migration branch

Build the CLI with Cargo. The compiler checks Kyna and emits Rust for the host toolchain. Core programs use rustc directly. Applications that use GUI, science, or services compile a generated Cargo project against locked dependencies. The Rust SDK exposes the same compiler, including module resolution. Desktop windows and Android activities use egui/eframe. The GUI, geometry, and regression APIs are built into the compiler and no longer require a separate native-library installer on the Rust path.

```sh
cargo build --release --locked -p ky
target/release/ky check examples/language/recursive_functions.kyna
target/release/ky build examples/language/recursive_functions.kyna -o ./recursive-functions
./recursive-functions
```

The executable prints `factorial(6) 720` and `fibonacci(10) 55`. Additional examples exercise closures, classes, interfaces, exceptions, and module imports. Compatibility work continues on static diagnostics, project tooling, and editor integration. The pinned C++ baseline is available in revision `fc361b3`. Its recorded language cases run against the Rust CLI in CI.

Run `cargo test --workspace --locked` for Rust tests. Run `python3 tests/rust_native/verify_legacy_cases.py target/release/ky` for the recorded expectations. With a separately built C++ reference executable, run `python3 tests/rust_native/verify_parity.py build-release/bin/ky target/release/ky` to compare successful programs and runtime failures against the C++ CLI. Successful runs must match stdout, stderr, and exit status. Failure cases compare exit status, stdout, and diagnostic code. Source excerpts and runtime stack traces remain a gap.

### First macOS arm64 measurement

On the development Mac, the C++ Release build of `fc361b3` passed 57/57 CTest cases. The compiled shared fixture matched the reference on exit status, stdout, and stderr. With rustc 1.98.1 the fixture produced a 471,528-byte arm64 Mach-O executable. Its sole reported dynamic dependency was libSystem.

For that fixture, median wall time across five measured runs after two warmups was 99 ms to compile and 3.0 ms to launch and finish. A separate macOS `/usr/bin/time -l` run reported maximum RSS of 98,598,912 bytes for the build command and 1,884,160 bytes for execution. These are developer-machine observations for a small program. Representative workloads and per-stage timings remain open.
