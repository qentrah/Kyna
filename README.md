# ![Kyna](docs/assets/kyna-masthead.svg)

Kyna is a statically typed programming language for writing scripts, HTTP services, and native applications. Its compiler checks your code, translates it to Rust, and builds an executable for your platform. The same checker powers the CLI and the VS Code extension.

[Get started](#get-started) · [Benchmarks](#benchmarks) · [Language specification](docs/language-spec.md) · [VS Code](editors/vscode-kyna/README.md) · [Releases](https://github.com/qentrah/Kyna/releases)

## Get started

Build the native compiler from `main` with Rust, Cargo, and your platform’s linker. Then run the example below.

```sh
git clone https://github.com/qentrah/Kyna.git
cd Kyna
cargo build --release --locked -p ky
./target/release/ky run examples/match.kyna
```

```kyna
fn label(value: int): str {
    return match (value) {
        0 => "zero";
        1 => "one";
        _ => "other";
    };
}

print(label(1));
```

The program prints `one`. The parameter type is `int`, each branch returns a `str`, and `_` covers the remaining integers. To build the same program as a standalone executable, run the following from the checkout.

```sh
./target/release/ky build examples/match.kyna -o label
./label
```

On Windows, use `.\target\release\ky.exe`, pass `-o label.exe`, and run `.\label.exe`.

<details>
<summary>Install the published preview with npm</summary>

The npm preview packages the earlier bytecode compiler. To try that release with Node.js 18 or newer, install the CLI and create a project.

```sh
npm install --global @kyna-language/cli@preview
ky new hello --template minimal
cd hello
ky run
```

Bun, shell, and PowerShell installation instructions are in the [distribution guide](docs/distribution.md).

</details>

## Writing Kyna

- **Types and bindings.** Use `const` for an immutable binding and `var` for a mutable one. Kyna infers local types. Write `str?` when a string may be `null`. [Type system](docs/type-system.md)
- **Functions and modules.** Pass a typed function as an argument, capture local state in a closure, or share an interface with `import type`. [Runnable examples](examples/language/) · [Modules](docs/modules.md)
- **Projects.** Start with the `minimal` or `backend` template. Use `ky check` to check a project, `ky run` to execute it, and `ky dev` to watch an HTTP service as you edit. [Project guide](docs/projects.md)
- **Compiler inspection.** Use `ky tokens`, `ky ast`, `ky hir`, or `ky mir` on a source file to see how the compiler processes it. Use `ky repl` to try expressions interactively. [Compiler architecture](docs/architecture.md)

## Benchmarks

On an Apple M4, Kyna processed **259.32 million actor updates per second** in the headless game benchmark. One update moves one actor for one tick and records collisions in its grid cell. Each executable processes 32,768 actors × 240 ticks = 7,864,320 updates and must produce the same checksum.

![Game simulation throughput in millions of actor updates per second. C++ 262.14, Kyna 259.32, Rust 251.21, Kyna with cached runtime 217.19, and Lua 23.66.](docs/assets/game-throughput.png)

Throughput is the work per run divided by the median wall time of eight executions, including process startup and initialization. Kyna delivered about 11 times Lua’s throughput on this workload. The paired 95% intervals for Kyna versus Rust and C++ both include parity, so this run cannot establish a speed lead among the three.

<details>
<summary>Exact timings and throughput</summary>

| Toolchain | Check (ms) | Build (ms) | Run (ms) | Million actor updates/s |
| --- | ---: | ---: | ---: | ---: |
| Kyna | 7.04 | 530.69 | 30.33 | 259.32 |
| Kyna with cached runtime | — | 374.61 | 36.21 | 217.19 |
| Rust | 52.61 | 256.05 | 31.31 | 251.21 |
| C++ (saved executable) | — | — | 30.00 | 262.14 |
| Lua 5.4.8 (bytecode) | — | 4.49 | 332.36 | 23.66 |

Build times are medians of four builds. Kyna and Rust produce native binaries. Lua produces bytecode and executes it with the interpreter.

The check column measures `ky check` and Rust metadata compilation. A dash means the phase was unmeasured. The cached Kyna build reuses a prepared runtime library. The C++ executable was reused throughout.

</details>

[Build chart](docs/assets/benchmark-build.svg) · [Runtime chart](docs/assets/benchmark-runtime.svg) · [Recorded samples](docs/performance/game-apple-m4.json) · [Reproduce the benchmarks and diagnostic comparisons](tools/benchmark/README.md)

## Built with Kyna

The native showcase opens an egui window, draws a convex hull, and predicts values from a fitted regression model. The example keeps the button callbacks and drawing logic in Kyna. [Showcase source](examples/native/apps/showcase.ky) · [Native libraries](docs/libraries.md) · [Android builds](docs/android.md)

Kyna Music is a desktop player built with the earlier Qt toolchain. Its Kyna code manages search, playlists, the queue, and playback decisions. [Application and screenshots](https://github.com/qentrah/kyna-music) · [Build tour](https://github.com/qentrah/kyna-music/blob/main/docs/build-tour.md)

## Documentation

| For | Start here |
| --- | --- |
| Learning the language | [Documentation site](https://up-to-code.github.io/kyna-docs/) · [Language specification](docs/language-spec.md) · [Standard library](docs/stdlib.md) |
| Building applications | [Project templates](docs/projects.md) · [Runtime](docs/runtime.md) · [Application gallery](docs/built-with-kyna.md) |
| Working on the compiler | [Implementation status](docs/implementation-status.md) · [Testing](docs/testing.md) · [Contributing](CONTRIBUTING.md) |
| Following the project | [Roadmap](ROADMAP.md) · [Safety status](docs/safety-upgrade-status.md) · [Report an issue](https://github.com/qentrah/Kyna/issues) · [Security](SECURITY.md) |

Created and maintained by Ahmed Mansour with help from open-source contributors and coding agents. [MIT license](LICENSE)
