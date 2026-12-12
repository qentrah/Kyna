# Headless orbit and depth test

This [scene prototype](https://github.com/qentrah/Kyna/issues/79) keeps the camera, typed blocks and dimension checks in Kyna. A standalone Wasm export produces four camera components followed by two seven-number block records. The Node adapter casts perspective rays through the boxes. It checks the nearest surface from both sides, the gap between blocks from the side and every pixel after reversing draw order. No graphics library or game engine is required.

```sh
ky build tools/benchmark/scene/scene.ky --target wasm32-unknown-unknown --export scene -o scene.wasm
node tools/benchmark/scene/check.mjs scene.wasm
ky run tools/benchmark/scene/invalid.ky --json
```

The last command intentionally fails. Standalone Wasm lacks exceptions, so invalid dimensions return an empty frame. The native wrapper reports KVM2301 on the throw in `checkedFrame` and includes the call site of the invalid width. [Issue #109](https://github.com/qentrah/Kyna/issues/109) tracks internal names leaking into these frames. The diagnostic points to the validation code and caller, without a separate range on the numeric literal.

[Apple M4 samples](m4.json) include two discarded warmup orbits followed by eleven timed orbits of 120 frames each. Median time per frame was 1,488 ns for Kyna scene construction, boundary checks and host copies, then 35,419 ns for the JavaScript renderer at 65 × 65. These are CPU measurements for two blocks. They exclude compilation, module loading and display.
