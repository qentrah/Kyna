# WebAssembly builds

Save this Kyna function in `sample.ky`.

```kyna
fn increment(x: int): int { return x + 1; }
```

Install the Rust target and build the module.

```sh
rustup target add wasm32-unknown-unknown
ky build sample.ky --target wasm32-unknown-unknown --export increment -o sample.wasm
```

Repeat `--export` for each public entry point. Rust callers can use
`kyna_sdk::build_wasm(source, output, &["increment"])` or
`ModuleProgram::build_wasm` for resolved projects. Each instance initializes
its Kyna globals once. The JavaScript host can call the function directly.

```js
const data = require("node:fs").readFileSync("sample.wasm");
const moduleWasm = new WebAssembly.Module(data);
const { increment } = new WebAssembly.Instance(moduleWasm).exports;
console.log(increment(41n)); // 42n
```

The compiler uses Rust's Wasm backend. Programs with exception handlers
or deferred calls need an unwind-enabled standard library and an engine with
Wasm exception handling. The default Rust Wasm standard library aborts on
errors. Install `rustup component add rust-src` for the default build. The compiler builds an unwind-enabled standard
library in a temporary Cargo package. This uses unstable `-Zbuild-std` and
sets `RUSTC_BOOTSTRAP=1` for that child process. Cargo may need to download
standard library dependencies. The normal scalar build invokes rustc directly.

To reuse a prepared standard library, run these commands from the Kyna
checkout with the same Rust toolchain used for `ky build`.

```sh
python3 build_tools/wasm_sysroot.py "$PWD/target/wasm-std"
export KYNA_WASM_SYSROOT="$PWD/target/wasm-std"
```

Preparation needs `rust-src` and the experimental build step once. With
this variable set, subsequent builds use rustc directly, including for
exceptions. Rebuild in a new directory after changing Rust versions.
The Wasm exception-handling target feature is still experimental.

For an example combining these features, build [portable values](../examples/language/portable_values.kyna)
with `ky build examples/language/portable_values.kyna --target wasm32-unknown-unknown --export verify -o values.wasm`.
The exported `verify()` returns 1 after checking binary32 rounding,
unsigned precision, nested generic arrays, queued work and UTF-8.

## Calling convention

| Kyna type | Wasm interface |
| --- | --- |
| Signed and unsigned integers | i64. JavaScript uses BigInt and reads unsigned results with `BigInt.asUintN(64, result)`. |
| `bool` | i32 with zero for false |
| `f32`, `f64` | Corresponding Wasm float |
| `void` | No result |
| `bytes` or UTF-8 `str` argument | Two i32 values giving the offset within the transfer buffer and byte count |
| `bytes` or UTF-8 `str` result | i32 byte count in the transfer buffer |

For byte arguments, call `kyna_bytes_reserve(size)` and write into exported
`memory` at the returned address. Argument offsets are relative to that
address. The module copies the input before executing the Kyna function.
For a byte result, call `kyna_bytes_ptr()` after the call and copy the
returned byte count. Refresh views after calls that might grow memory.

The scheduler needs no imports for ordinary tasks. Modules using `delay`
require two host functions under `kyna`. Supply a monotonic millisecond
clock `now_ms() -> i64` and a synchronous `wait_ms(i64)` that lets time
advance. JavaScript hosts use BigInt for these milliseconds. A simulated
clock works for deterministic tests. A real blocking wait belongs on a worker.

Use concrete scalar or byte wrappers for generic functions and structured
values. Kyna implements the language operations inside the module. The host
supplies the clock for timers and transfers binary data across the boundary.

## Host adapters

Import [instantiateKyna](../tools/wasm/host.mjs) to provide GUI, service,
filesystem and science operations from JavaScript. The compiler sends each
call to the host using the runtime name in the compiler builtin catalog.
Only supply operations that the module should be allowed to call. A missing
adapter or a JavaScript exception raises `KHOST2010` in Kyna.

```js
import { instantiateKyna } from "./tools/wasm/host.mjs";
const api = instantiateKyna(moduleWasm, {
  geometry_distance(a, b) {
    return Math.hypot(...a.map((x, i) => Number(x) - Number(b[i])));
  },
  gui_window(title, width, height) {
    return createWindow(title, Number(width), Number(height));
  }
});
```

The host supplies `createWindow` and returns a BigInt handle. Use BigInt for
integers, Number for floats, Uint8Array for bytes, and ordinary strings,
arrays, records, booleans or null for other data. Release retained callbacks
with `callback.release()` after unsubscribing. The host can pass timer imports
as the third argument to `instantiateKyna`.

The bridge is synchronous. Deferred file and fetch calls invoke the matching
host operation when dispatched. Use a worker for blocking adapters. The
module does not bundle native windowing, networking or science libraries.
