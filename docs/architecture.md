# Compiler architecture

Both the CLI and Rust clients call the same SDK. The SDK resolves source modules, project dependencies and editor overlays. The compiler parses source and checks its types, then creates a checked program with resolved declarations, operations, and source locations.

The backend translates the program to Rust. A core program builds with rustc and the embedded Kyna runtime. A program using GUI, scientific computing or host services builds through Cargo with the corresponding Rust crates. The resulting executable starts directly on the target operating system. The REPL evaluates checked operations in a persistent session and retains bindings and captures across submissions.

An optional [WebAssembly library target](webassembly.md) exposes selected scalar functions through the same checked backend.

Use `ky tokens` to inspect the lexer output, `ky ast` to list source declarations, `ky hir` to see the compiler's resolved operations and `ky mir` to inspect generated Rust MIR. The module-aware SDK and CLI remap diagnostics to the source module.

## How to isolate a change

Open the [interactive change map](isolation.html) locally or in T3. Select a crate to see the order for testing its callers. **Try a dependency** checks a proposed direct Cargo relationship against [rules.json](../rules.json) without changing the repository.

Use the same approach at any scale. Give each capability a single owner. Define the inputs, outputs, error behavior and state lifetime at its boundary. Keep implementation details private. Test the owner with controlled inputs, then exercise its public interface from the nearest consumer. Follow callers in reverse dependency order until reaching a public entry point. An independent sibling should continue to build and pass its tests without the edited owner.

For example, a change to HTTP body parsing starts in the services crate. Reproduce any incorrect byte count in a service test. Verify the runtime adapter through a Kyna request handler and test a compiled application. The GUI and science crates should need no changes. An HTTP server that needs to notify a window can return data to the caller, which can update the GUI. A dependency from services to GUI would break standalone use.

### What the checks cover

| Check | Evidence |
|---|---|
| `python3 -B tests/tooling/verify_isolation.py --owner kyna-services --plan` | Validates the declared graph and prints the owner and all callers without building. |
| `python3 -B tests/tooling/verify_isolation.py --owner kyna-services` | Runs that plan, stopping at the first failed package. Substitute any of the seven package names. |
| `python3 -B tests/tooling/verify_isolation.py` | Runs each host in a temporary workspace without sibling sources. Tests the runtime with the three host sources available, without the compiler, SDK or CLI, across four feature combinations. |
| `python3 -B tests/tooling/test_isolation.py` | Simulates missing edges, skipped layers, changed feature gates and path substitutions in memory. Rejects stale map data. |

Run `cargo fetch --locked` first on a cold checkout. Isolated package tests use Cargo offline. The compiler, SDK and CLI use package-scoped tests in the real workspace because their build scripts and fixtures require the host sources, templates or installer assets. The compiler packages host files for generated applications. These packaging inputs also count when finding consumers.

The graph cannot prove semantic compatibility. Validate callers outside Cargo, such as editor integrations, public SDK consumers and Wasm hosts. The live database test needs a separate PostgreSQL instance. Run the full [PR comparison](../tools/benchmark/pr/README.md) after focused checks.
