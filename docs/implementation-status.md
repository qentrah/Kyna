# Implementation status

Kyna builds native executables through the Rust toolchain. The CLI and Rust SDK share a frontend, module loader and native backend. The interactive shell retains a Rust evaluator session between submissions. Desktop and Android GUI programs use egui/eframe.

| Area | Verification |
| --- | --- |
| Language and typing | Workspace tests, source-level compatibility cases and CLI type contract tests |
| Runtime errors | Runtime failure fixtures exercise exit status, diagnostic codes and source locations |
| Projects and editor integration | Project templates, source overlays, formatting, dependency locks and CLI installation verifiers |
| Native applications | Desktop GUI, geometry, mesh and regression examples in the native package workflow |
| Android | ARM64 cross-build, with a separate emulator lifecycle check |
| Distribution | CLI and SDK archive staging on Windows x64, macOS x64/ARM64 and Linux x64/ARM64 |

Historical implementation details and measured baselines are available in the [migration plan](plans/rust-native-compiler.md). A source build requires Cargo, rustc and a platform linker. Running a compiled application requires the corresponding target platform.
