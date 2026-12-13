# Runtime boundaries

The allowed Cargo dependencies and adapter size limit live in [rules.json](../rules.json). Read dependencies from left to right.

```text
ky → kyna-sdk → kyna-compiler → kyna-runtime
                                   ├─ kyna-services
                                   ├─ kyna-science
                                   └─ kyna-gui
```

[Issue #111](https://github.com/qentrah/Kyna/issues/111) exposed a dependency that Cargo could not see. The interactive runtime included three files from the compiler. A partial checkout with all declared runtime dependencies still failed to compile.

The [runtime module list](../crates/kyna-runtime/src/lib.rs) now compiles adapters for the REPL and embeds the same modules for native emission. The compiler selects source bundles for the program. The compiler build script still packages host crate sources for generated projects. The CLI also embeds installers and templates. Building those packages from source still requires their packaging inputs.

## Adding a host operation

1. Implement and test the operation in its host crate. Keep Kyna value conversion in a runtime adapter. Import the helpers that it needs explicitly.
2. Add new modules to the runtime adapter list. Use a private helper module for shared conversions. Keep each adapter at or below 300 lines.
3. Register the language signature, evaluator dispatch and emission support in the compiler. Exercise the public CLI and REPL with the same values and errors.
4. After fetching workspace dependencies, run `python3 tests/tooling/verify_isolation.py` with Python 3.11 or later. It checks the dependency graph and builds the runtime in a temporary workspace containing only the host crates and runtime. It checks four feature combinations offline. The Cargo artifact cache can be shared.
5. Run the workspace tests, formatting and strict Clippy checks. Compare affected benchmarks with matching outputs before reporting a speedup.
