# Kyna development

For README and documentation changes, follow the [writing guide](docs/writing-guide.md). Run the examples, check relative links and trace measurements to the original reports before publishing.

The workspace manifest lists the crates. Keep implementation in the crate that owns the behavior.

- `crates/ky` owns command-line arguments, projects, dependency management and the terminal.
- `crates/kyna-sdk` exposes checking, module resolution, building and execution to Rust callers.
- `crates/kyna-compiler` parses and checks source, emits native programs and evaluates interactive submissions.
- `crates/kyna-runtime` implements Kyna values and operations for generated programs.
- `crates/kyna-gui`, `kyna-science` and `kyna-services` supply the GUI, scientific and host APIs.

Keep diagnostics stable and include relevant source spans. When adding a builtin, update its frontend signature and the matching runtime implementation, and exercise it through the public SDK or CLI. Check interactive behavior when a change affects the evaluator.

Run `cargo fmt --all --check`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`. The CLI and external SDK consumer tests exercise the public entry points. Record representative measurements for compiler infrastructure changes.

The release workflows stage Cargo-built artifacts. Keep the npm installer, shell installer and PowerShell installer on the same native archives and SHA-256 checksums.

## Record language gaps when building with Kyna

For each feature, identify which pieces run in Kyna and which rely on another language or runtime. Check the current SDK, CLI, standard library, and runnable examples for a native solution. Verify the limitation with a minimal example or the responsible implementation. Document the working alternative and why it was used.

Search open and closed issues in qentrah/Kyna before filing. Link an existing issue when it covers the gap. For a new verified gap, file a focused GitHub issue with the observed behavior, proposed API or improvement, and an acceptance test. Keep credentials, private data, and local machine paths out of public reports. Record issue links alongside the feature documentation.
