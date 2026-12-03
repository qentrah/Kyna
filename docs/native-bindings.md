# Native functions

Kyna programs call GUI, geometry, and regression functions directly. The compiler checks their argument and result types, emits calls to Rust adapters, and builds the required implementation into the executable.

```sh
ky build examples/native/apps/gui_smoke.ky -o gui-smoke
./gui-smoke
ky run examples/native/apps/hull.ky
ky run examples/native/apps/regression.ky
```

## GUI callbacks

Pass a zero-argument function returning `void` to `guiAfter` or `guiButton`. Pass a function taking a lifecycle state string and returning `void` to `guiOnLifecycle`. Use `guiUnsubscribe` with a timer or lifecycle handle to cancel it. `guiRun()` dispatches events on the application thread until it closes. Each SDK session retains its widgets and registered callbacks across submissions.

The [desktop example](../examples/native/apps/gui_smoke.ky) shows button and timer callbacks. The [Android example](../examples/native/apps/android_lifecycle.ky) observes focus changes.

## Third-party extensions

The former C ABI v1 and v2 plugin loaders were part of the C++ toolchain. Existing compiled extensions need a source port before a Rust build can use them. Register ported Rust functions in an embedded session with `Session::register_host_function`. Their typed signatures participate in Kyna checking. The borrowed host context can invoke Kyna callbacks during the call. See the [embedding migration guide](cpp-api-migration.md).
