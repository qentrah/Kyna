# Portable packages

Build the CLI with `cargo build --locked --release -p ky`. Stage the release in a new directory with `python3 build_tools/packaging/stage_rust.py cli package`. Staging creates both executable names, copies the Rust SDK and templates, collects dependency licenses, hashes the binaries, and checks the relocated compiler and SDK.

For native applications use `python3 build_tools/packaging/stage_rust.py apps desktop-apps`. The staging script builds and launches the GUI, hull, mesh and regression examples. Linux runners use a display or Xvfb. The release workflows archive and attest the resulting target-specific packages. Stable releases sign and verify the native binaries and require macOS notarization.
