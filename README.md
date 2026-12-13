# ![Kyna](docs/assets/kyna-masthead.svg)

Kyna is a statically typed language for native programs and HTTP services. You can also compile a Kyna function to WebAssembly and call it from JavaScript.

## How high can you jump?

Launch at 10 metres per second with gravity set to 10 metres per second squared. This function calculates your height in metres and returns zero once you land.

```kyna
export fn jumpHeight(speed: float, seconds: float): float {
    const gravity = 10.0;
    const height = speed * seconds - 0.5 * gravity * seconds * seconds;
    return math.max(0.0, height);
}
```

A native program imports the function and samples the jump every half second.

```kyna
import { jumpHeight } from "./physics.kyna";

loop (var tick = 0; tick <= 4; tick = tick + 1) {
    const seconds = tick * 0.5;
    print(seconds, jumpHeight(10.0, seconds));
}
```

## Run it locally

Install the CLI from source with Git, Rust, Cargo and a system linker.

```sh
git clone https://github.com/qentrah/Kyna.git
cd Kyna
cargo install --path crates/ky --locked
ky run examples/jump/main.kyna
```

The first column is time in seconds. The second is height in metres.

```text
0 0
0.5 3.75
1 5
1.5 3.75
2 0
```

Try changing `10.0` to `20.0` in [main.kyna](examples/jump/main.kyna). At two seconds you’ll be 20 metres up.

## Call the same function from JavaScript

The experimental WebAssembly target compiles the physics module on its own. From the repository root, build it and run the result with Node.js in a POSIX shell.

```sh
rustup target add wasm32-unknown-unknown
ky build examples/jump/physics.kyna --target wasm32-unknown-unknown --export jumpHeight -o jump.wasm
node --input-type=module <<'JS'
import { readFileSync } from 'node:fs';
const { instance } = await WebAssembly.instantiate(readFileSync('jump.wasm'));
console.log(instance.exports.jumpHeight(10, 1));
JS
```

This prints `5`, the same peak height as the native program. The module needs no host imports.

[Language guide](docs/language-spec.md) · [Build an HTTP service](docs/projects.md) · [Benchmarks](tools/benchmark/README.md) · [MIT license](LICENSE)
