# Android ARM64 GUI applications

The Rust compiler exports an Android NativeActivity project. The generated application links Kyna code, its Rust runtime, and the egui/eframe GUI backend into the activity library. Desktop and Android share widget layout, drawing, input, and callback handling. On Android the activity supplies the event loop.

## Build the lifecycle example

Install Rust, cargo-apk 0.10.0, JDK 17, Android SDK platform 35, build tools 35.0.0, and NDK 26.1.10909125. Set `ANDROID_HOME` to the SDK directory.

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk --locked --version 0.10.0
cargo run --release --locked -p ky -- build tools/android-shell/assets/main.ky --gui-project build-android
cd build-android
ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/26.1.10909125" cargo apk build --lib
```

The Optional native packages workflow exports the program, builds an APK, and signs the smoke artifact with an ephemeral certificate. Its hosted Linux runner builds the same application for an x86_64 Android emulator, installs that APK, launches it, backgrounds and resumes the activity, and waits for the timer, callback, and clean shutdown. Production distribution requires the application's own signing key.

## Verification status

The Rust GUI crate and an exported Kyna GUI application have passed Cargo checks for `aarch64-linux-android`. APK linking, installation and lifecycle behavior require verification with the Android SDK/NDK and a device or emulator. Historical Qt shell test results apply to the previous backend.
