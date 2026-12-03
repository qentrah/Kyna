# Kyna development

The workspace manifest lists the crates. Keep implementation in the crate that owns the behavior.

- `crates/ky` owns command-line arguments, projects, dependency management and the terminal.
- `crates/kyna-sdk` exposes checking, module resolution, building and execution to Rust callers.
- `crates/kyna-compiler` parses and checks source, emits native programs and evaluates interactive submissions.
- `crates/kyna-runtime` implements Kyna values and operations for generated programs.
- `crates/kyna-gui`, `kyna-science` and `kyna-services` supply the GUI, scientific and host APIs.

Keep diagnostics stable and include relevant source spans. When adding a builtin, update its frontend signature and the matching runtime implementation, and exercise it through the public SDK or CLI. Check interactive behavior when a change affects the evaluator.

Run `cargo fmt --all --check`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`. The CLI and external SDK consumer tests exercise the public entry points. Record representative measurements for compiler infrastructure changes.

The release workflows stage Cargo-built artifacts. Keep the npm installer, shell installer and PowerShell installer on the same native archives and SHA-256 checksums.
