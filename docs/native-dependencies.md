# Native application dependencies

| Kyna operations | Rust implementation | Cargo dependencies |
| --- | --- | --- |
| Windows, widgets, drawing and lifecycle | `kyna-gui` | egui/eframe with the Glow renderer, image, and android-activity on Android |
| Orientation, convex hulls, intersections and meshes | `kyna-science` | robust predicates |
| Regression training and prediction | `kyna-science` | nalgebra |
| Formats, HTTP, PostgreSQL and hashing | `kyna-services` | serde_json, toml, roxmltree, ureq, rustls, postgres, sha2 |

The compiler exports Cargo projects with a lockfile and local source for the application crates. Cargo selects the optional crates required by compiled operations. On a build machine, Cargo needs the registry dependencies or a populated local cache. The resulting executable uses the target platform's system libraries and windowing facilities. Desktop GUI programs require a graphical session. CI uses a virtual X11 display on Linux.

The release staging tool writes the dependency names, versions, license identifiers and available license files to `licenses/`. It also hashes each delivered executable in `runtime-inventory.json`. The SDK source distribution carries workspace manifests and the locked dependency versions.

Use the [Android build guide](android.md) to export a NativeActivity project, build an APK with the Android NDK, and run the lifecycle smoke.
