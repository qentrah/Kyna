# Libraries

The Rust compiler recognizes builtins and links the supporting crates when the application needs them.

| Domain | Implementation | Examples |
| --- | --- | --- |
| GUI | egui/eframe windows, text, buttons, input, layout, drawing and timers | [GUI callback](../examples/native/apps/gui_smoke.ky) |
| Geometry | Hull and OFF mesh operations in kyna-science | [Hull](../examples/native/apps/hull.ky), [mesh](../examples/native/apps/mesh.ky) |
| Machine learning | Regression models in kyna-science | [Regression](../examples/native/apps/regression.ky) |
| Host services | Files, processes, formats, database and networking | [Language examples](../examples/language/) |

Compile an example with `ky build examples/native/apps/hull.ky -o hull` and run the executable. See the [Android guide](android.md) for GUI project export.
