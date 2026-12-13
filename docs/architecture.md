# Compiler architecture

Both the CLI and Rust clients call the same SDK. The SDK resolves source modules, project dependencies and editor overlays. The compiler parses source and checks its types, then creates a checked program with resolved declarations, operations, and source locations.

The backend translates the program to Rust. A core program builds with rustc and the embedded Kyna runtime. A program using GUI, scientific computing or host services builds through Cargo with the corresponding Rust crates. The resulting executable starts directly on the target operating system. The REPL evaluates checked operations in a persistent session and retains bindings and captures across submissions.

Use `ky tokens` to inspect the lexer output, `ky ast` to list source declarations, `ky hir` to see the compiler's resolved operations and `ky mir` to inspect generated Rust MIR. The module-aware SDK and CLI remap diagnostics to the source module.

## Where changes belong

The [Go compiler guide](https://github.com/golang/go/blob/master/src/cmd/compile/README.md) describes the boundary between syntax, type checking, intermediate representation, and native code generation. Kyna follows those boundaries with a smaller pipeline. Its parser resolves types and produces checked operations in one frontend.

- The SDK resolves file and package paths for both `include` and `import`. The compiler owns the standard namespace catalog so single-source checks and module-aware checks agree about builtins.
- The frontend checks function signatures, class visibility, and structural interfaces. It records source spans before lowering. Both interactive evaluation and native emission consume the checked program.
- The native backend recognizes local array loops only when the array cannot escape and the loop bound is stable. The runtime reserves storage and appends the integer range. If reservation fails, the original loop runs. Traced execution uses that loop too, preserving the operation that raised an error.
- The integer emitter passes a source location callback to checked operations. The runtime invokes it on failure, so successful arithmetic avoids a diagnostic stack update. Operand expressions keep their own locations.
- A conditional write to an unshared local integer array can select between the old and new value when both operands and the index are simple reads or constants. If tracing is active, the selected operation overflows, or a selected index is invalid, the original checked code handles the write. The condition runs once.
- Standalone builds share a runtime archive keyed by the Rust toolchain, flags, relevant environment settings and runtime source. The compiler validates its SHA-256 digest before linking. The build lock serializes cache repair. Each executable is built in its own directory beside the requested destination and published by rename.
- On macOS with a standard rustup installation, the backend asks rustup for the active compiler and fingerprints its release manifest. It resolves the default Apple SDK and linker concurrently when the environment leaves them at their defaults. An explicit `RUSTC` keeps the configured compiler and the version probe.
- The CLI owns template selection, dependency setup, and route generation. Kyna source composes the server, middleware and handlers. The Rust service library owns sockets, HTTP parsing and response transport.

See the [native comparison](performance/zig-apple-m4.md) for cold and warm build costs and the [module guide](modules.md) for resolution rules.

## Adding a feature

Start with the ownership map in [rules.json](../rules.json). The CLI calls the SDK, the SDK calls the compiler, and the compiler uses the runtime. The runtime can enable service, science and GUI dependencies individually. The compiler build script also embeds those support crates as distribution files for native builds. The compiler cannot be built from its directory alone.

1. Write a small Kyna example with the expected output and a failing example with its expected error code and span.
2. For a builtin, declare the signature in the compiler frontend. Put value conversion in the runtime adapter and protocol work in the host crate. Both the evaluator and generated program use the same adapter source.
3. For a syntax change, follow the checked operation through the evaluator and native backend. The backend root owns program assembly, functions and shared state. Use `backend/expressions.rs` for expression lowering and `backend/statements.rs` for control flow. Keep optimization eligibility and fallback together.
4. Expose only what the caller needs. Add a private module next to the owner first. When it needs children, put them in a directory matching the module name. Extract by responsibility and test the resulting public behavior.
5. Run the checks in [rules.json](../rules.json) and the [benchmark suite](../tools/benchmark/README.md#platform-and-calculation-reports) when the change affects performance.

CI checks crate names, declared workspace dependency direction, documented folders and direct literal Rust includes across crate directories. The checker does not analyze generated paths, all macro expansions or behavior. File size is a review prompt. The remaining conventions require review.

## Running a single file in Docker

Build from the repository root with Docker BuildKit. The isolated image builds the local CLI without interactive GUI support. The separate release Dockerfile still installs published artifacts. Building the local image downloads Rust dependencies. The runner reads a single program from standard input and starts a fresh container each time.

```sh
docker build -f containers/isolated.Dockerfile -t kyna-isolated:local .
printf 'print(6 * 7);\n' | containers/isolated.sh run
printf 'const n: int = false;\n' | containers/isolated.sh check
```

The runner sets UID 10001, drops capabilities, disables networking, prevents privilege gains, uses a read-only root and has no host mounts. It allows one CPU, 768 MiB of memory, 64 processes and 256 MiB of temporary writable storage. A 30-second deadline includes reading input and compiling. The container is removed on exit. Use this for standalone core examples. Project imports, GUI, network services and dependencies that need downloads require a different environment. The live benchmarks run on the host with disposable local fixtures. This setup has not been audited for hostile multi-tenant use.
