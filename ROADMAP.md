# Kyna roadmap

## Implementation status

Kyna supports native compilation, the interactive evaluator and [WebAssembly exports](docs/wasm.md).
See the [implementation status](docs/implementation-status.md) and
[type system](docs/type-system.md) for current behavior. The bytecode
milestones below describe longer-term work.

## Remaining milestones

- Replace recursive syntax ownership with an arena and stable typed IDs.
- Add resolved HIR, typed HIR, control-flow analysis, explicit MIR, and complete syntax-to-bytecode lowering.
- Move all execution to the bytecode VM and remove the temporary tree-walk compatibility engine.
- Extend async file and HTTP operations to other host APIs and bring exceptions and async functions to bytecode.
- Complete generational GC, write barriers, heap path/dominator inspection, and async root tracing.
- Complete Unicode text, typed JSON decoding, collection iterators, process controls, HTTP server, DNS/IP, and TCP/UDP APIs.
- Deliver LSP, DAP, formatter, linter command, test runner, documentation tool, and path/Git package manager.
- Pass clean-machine Windows, Linux, and macOS installation tests with signed release artifacts.

## Deferred beyond 1.0

- JIT execution.
- Shared-memory multithreading.
- A central package registry.
- A first-party GUI framework.
