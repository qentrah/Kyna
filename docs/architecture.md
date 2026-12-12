# Compiler architecture

Both the CLI and Rust clients call the same SDK. The SDK resolves source modules, project dependencies and editor overlays. The compiler parses source and checks its types, then creates a checked program with resolved declarations, operations, and source locations.

The backend translates the program to Rust. A core program builds with rustc and the embedded Kyna runtime. A program using GUI, scientific computing or host services builds through Cargo with the corresponding Rust crates. The resulting executable starts directly on the target operating system. The REPL evaluates checked operations in a persistent session and retains bindings and captures across submissions.

An optional [WebAssembly library target](webassembly.md) exposes selected scalar functions through the same checked backend.

Use `ky tokens` to inspect the lexer output, `ky ast` to list source declarations, `ky hir` to see the compiler's resolved operations and `ky mir` to inspect generated Rust MIR. The module-aware SDK and CLI remap diagnostics to the source module.
