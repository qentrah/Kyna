# Standalone WebAssembly libraries

The experimental WebAssembly target builds checked Kyna functions into a
library. The host supplies input and rendering. The library needs no WASI,
JavaScript glue generator or browser imports. Install the Rust standard library
for the [bare WebAssembly target](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)
in the toolchain used by ky.

[Open the offline experiments and video archive](experiments/README.md) to see the target running water simulations and a playable 3D course.

Save this as `counter.ky`.

```kyna
var total = 7;
fn add(delta: int): int {
    total = total + delta;
    return total;
}
fn reset(): void { total = 7; }
```

```sh
rustup target add wasm32-unknown-unknown
ky build counter.ky --target wasm32-unknown-unknown --export add --export reset -o counter.wasm
```

Run the following as a Node ES module.

```js
import { readFileSync } from 'node:fs';
const { instance } = await WebAssembly.instantiate(readFileSync('counter.wasm'));
const { add, reset } = instance.exports;
console.log(add(5n)); // 12n
reset();
console.log(add(1n)); // 8n
```

The SDK provides `kyna_sdk::build_wasm(source, output, &["add", "reset"])`
for one source and `ModuleProgram::build_wasm(output, exports)` for projects.
List each function defined in the entry file explicitly, including private
functions intended for the host. A module import alone cannot be re-exported
through this flag. Wrap it in an entry function. The toolchain can also expose
linear memory and metadata globals. Treat memory as internal to the module.

| Kyna | WebAssembly | JavaScript |
| --- | --- | --- |
| int | i64 | BigInt |
| float | f64 | Number |
| bool | i32 | 0 or 1 on return, any nonzero argument is true |
| void | no result | undefined |

Global initialization runs on the first exported call per instance. Each
instance keeps separate mutable globals. Arrays, records and strings can be
used internally. The compiler rejects unsupported signatures, duplicate names,
missing functions and reserved names such as memory and names beginning with
two underscores (KWASM1001). It validates the entire checked program, including
unused functions. Printing, host services, argument access and exception
handling are unavailable (KWASM1002). Runtime failures trap. Discard the
instance after a trap. Toolchain and publication errors use KWASM1003.
Use `--diagnostic-format json` for structured build reports.

The backend uses the same checked operations as native execution. Only the
entry point, export wrappers and rustc target settings differ. No graphics
dependency enters the compiler. The design follows the distinction between
modules and their instances in [Haas et al., PLDI 2017](https://pldi17.sigplan.org/details/pldi-2017-papers/48/Bringing-the-Web-up-to-Speed-with-WebAssembly).
See [#85](https://github.com/qentrah/Kyna/issues/85).

## Verification

Run `cargo test --locked -p ky --test wasm --test flat_arrays` with Node and
the Rust target installed for the execution checks. The tests exercise a
linked module, large integer precision, state isolation, deterministic output,
source protection and diagnostics. The optional game, browser assets and
rendering tests live in the separate Kyna Labs project.

On an Apple M4 with Rust 1.98.1, the debug CLI checked a 1,024-integer
literal and an indexed read in 4.80 ms median across 11 processes.
Compiling the external Skyrail entry and its modules with six exports took
787.74 ms median across five processes, including optimized rustc and linking.
Each series excluded one warmup and included CLI startup. Two fresh builds
produced identical offline bundles. These figures describe one local machine.
