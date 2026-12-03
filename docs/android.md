# Android ARM64 GUI applications

The Rust compiler exports an Android NativeActivity project. The generated application links Kyna code, its Rust runtime, and the egui/eframe GUI backend into the activity library. Desktop and Android share widget layout, drawing, input, and callback handling. On Android the activity supplies the event loop.

## Build the lifecycle example

Install Rust, cargo-apk 0.10.0, JDK 17, Android SDK platform 35, build tools 35.0.0, and NDK 26.1.10909125. Set `ANDROID_HOME` to the SDK directory.

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk --locked --version 0.10.0
cargo run --release --locked -p ky -- build examples/native/apps/android_lifecycle.ky --gui-project build-android
cd build-android
ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/26.1.10909125" cargo apk build --lib
```

The Optional native packages workflow signs the ARM64 and emulator APKs with ephemeral test keys and verifies their signatures. Pull requests that affect the native packages run the lifecycle smoke on a hosted x86_64 emulator. A manual workflow run can select the same emulator check. The smoke backgrounds the application after its first active event, resumes it, and checks that the Kyna lifecycle handler schedules the timer that closes the application. Production distribution requires the application's own signing key.
