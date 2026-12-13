# Headless orbit and depth test

This [scene test](https://github.com/qentrah/Kyna/issues/79) keeps the camera, typed blocks and dimension checks in Kyna. A standalone Wasm export produces four camera components followed by two seven-number block records. The Node adapter casts perspective rays through the boxes. It checks the nearest surface from both sides, the gap between blocks from the side and every pixel after reversing draw order. No graphics library or game engine is required.

```sh
ky build tools/benchmark/scene/scene.ky --target wasm32-unknown-unknown --export scene --export grid -o scene.wasm
node tools/benchmark/scene/check.mjs scene.wasm
node tools/benchmark/scene/native.mjs target/debug/ky
```

The native test checks valid and invalid input, including an intentional failure. Standalone Wasm lacks exceptions, so invalid dimensions return an empty frame. The native wrapper reports KVM2301 on the throw in `checkedFrame` and includes the call site of the invalid width. [Issue #109](https://github.com/qentrah/Kyna/issues/109) covers the original internal names. The test requires source names. The diagnostic points to the validation code and caller, without a separate range on the numeric literal.

The original [Apple M4 samples](m4.json) include two discarded warmup orbits followed by eleven timed orbits of 120 frames each. Median time per frame was 1,488 ns for Kyna scene construction, boundary checks and host copies, then 35,419 ns for the JavaScript renderer at 65 × 65. These are CPU measurements for two blocks. They exclude compilation, module loading and display.

## Reusable box scenes

Import [boxes.ky](../../../examples/scene/boxes.ky) from a Kyna program. The [native example](validate.ky) demonstrates type imports and error handling. Start a frame with `begin(orbit(angle, radius))` using radians. Pass a typed `Part` to `appendPart`, or use `appendBox` when generating coordinates in a loop. Both paths reject nonfinite coordinates, nonpositive or nonfinite dimensions, and colors outside the 24-bit RGB range before modifying the frame. Check the boolean result before publishing. An invalid camera produces an empty array.

The optional [Node renderer](render.mjs) expects four camera values (x, z, rightX, rightZ) and seven values per axis-aligned box (x, y, z, width, height, depth, RGB). This adapter uses a horizontal camera and a fixed field of view. Kyna owns the scene and the Wasm export. The host owns the copy and pixel buffer.

## Procedural grid measurements

[Apple M4 results](grid-m4.json) report median microseconds per frame for building, exporting and copying the same box data. The runner alternates both paths in one Wasm instance, discards two warmups and measures eleven batches of 60 frames per path. It checks every box in each batch's final frame and verifies front-row occlusion separately. The grid timings exclude rasterization.

| Boxes | Typed parts | Scalar arguments | Frame bytes |
|---:|---:|---:|---:|
| 16 | 6.73 | 1.87 | 928 |
| 128 | 45.64 | 7.60 | 7,200 |
| 512 | 185.17 | 28.56 | 28,704 |

The scalar path avoids one temporary object per box. Both paths use the same validation and serialization code. The 512-box result is specific to this workload and excludes display time.
