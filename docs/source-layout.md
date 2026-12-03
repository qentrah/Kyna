# Source layout

| Directory | Responsibility |
| --- | --- |
| `crates/ky` | CLI, project commands, formatting and REPL |
| `crates/kyna-sdk` | Public Rust API and module loading |
| `crates/kyna-compiler` | Frontend, checked program, native backend and interactive evaluator |
| `crates/kyna-runtime` | Managed values, arithmetic, callbacks, diagnostics and runtime operations |
| `crates/kyna-gui` | Desktop and Android egui backend |
| `crates/kyna-science` | Geometry, meshes and regression models |
| `crates/kyna-services` | Host services, serialization, storage and networking |
| `templates` | Project files embedded by the CLI |
| `tests` | Compatibility fixtures and external tooling verifiers |
| `build_tools/packaging` | Artifact staging, signing and publication |

Cargo resolves the workspace dependency graph. Run `cargo tree --workspace --locked` to inspect it.
