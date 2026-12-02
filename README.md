# Kyna

<p align="center">
  <img src="docs/assets/qentrah-mark.svg" width="80" alt="Kyna by Qentrah">
</p>

<p align="center">
  <strong>A small, strongly typed programming language with a real compiler and a practical CLI.</strong>
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/@kyna-language/cli">npm</a>
  ·
  <a href="https://github.com/qentrah/Kyna/releases">Releases</a>
  ·
  <a href="https://up-to-code.github.io/kyna-docs/">Documentation</a>
  ·
  <a href="docs/language-spec.md">Language specification</a>
  ·
  <a href="editors/vscode-kyna/README.md">VS Code</a>
</p>

## Install

Install the current preview from the official npm organization:

```sh
npm install --global @kyna-language/cli@preview
ky --version
```

Other installation paths:

<details>
<summary>Bun, curl, and Windows PowerShell</summary>

```sh
# Bun must be allowed to run the verified native-install step.
bun add --global --trust @kyna-language/cli@preview

# macOS or Linux without a package manager.
curl -fsSL https://github.com/qentrah/Kyna/releases/download/v1.0.0-preview.3/install.sh | sh -s -- --channel preview --version 1.0.0-preview.3
```

```powershell
# Windows PowerShell without a package manager.
& ([scriptblock]::Create((irm 'https://github.com/qentrah/Kyna/releases/download/v1.0.0-preview.3/install.ps1'))) -Channel preview -Version 1.0.0-preview.3
```

The Bun package path currently requires Node.js 18+ for the command shim. The
direct installers do not require Node.js.

</details>

Each installer supports macOS and Linux on x64/ARM64, and Windows on x64. It
downloads the matching native release, verifies its SHA-256 checksum, and
provides both `ky` and `kyna` commands.

Create and run a project:

```sh
ky new hello --template minimal
cd hello
ky run
```

> Kyna is preview software. Read the [implementation status](docs/implementation-status.md)
> and [roadmap](ROADMAP.md) before using it in production.

## Built with Kyna

| Application | Kyna behavior | Source and guide |
| --- | --- | --- |
| Kyna Music | Local audio, search, playlists, likes, queue and playback decisions | [Source](https://github.com/qentrah/kyna-music) · [Build tour](https://github.com/qentrah/kyna-music/blob/main/docs/build-tour.md) |
| Native library showcase | GUI callbacks, convex hull drawing and regression predictions | [Kyna source](examples/native/apps/showcase.ky) · [Recording](docs/videos/README.md) |
| Hull viewer, mesh inspection and regression | Focused GUI, geometry and ML examples | [Application table](docs/built-with-kyna.md) |

Kyna Music passes Windows x64, Linux x64 and macOS ARM64 application and package tests. See the [application gallery](https://up-to-code.github.io/kyna-docs/docs/built-with-kyna), [screenshots](https://github.com/qentrah/kyna-music/tree/main/docs/screenshots) and [verification](docs/built-with-kyna.md).

## Benchmarks

Kyna's benchmark suite measures checking, builds, runtime, and error detection. The game simulation has equivalent workloads in Kyna, Rust, C++, and Lua. Every timed run must produce the expected checksum.

```sh
cargo build --release --locked -p ky
python3 tools/benchmark/compare_cpp.py --game-only --compare-rust --compare-precompiled   --cpp-executable /path/to/saved-cpp-game --lua /path/to/lua --luac /path/to/luac   --build-rounds 6 --rounds 24 --output build-benchmark/game-languages.json
python3 tools/benchmark/compare_diagnostics.py --lua /path/to/lua   --output build-benchmark/language-diagnostics.json
```

Example local run on Apple M4 at 32,768 actors and 240 frames. Values are medians of four builds and eight runtime samples in milliseconds.

| Toolchain | Check | Build | Runtime |
| --- | ---: | ---: | ---: |
| Kyna | 7.04 | 530.69 | 30.33 |
| Kyna with cached runtime | — | 374.61 | 36.21 |
| Rust | 52.61 | 256.05 | 31.31 |
| C++ (saved executable) | — | — | 30.00 |
| Lua 5.4.8 | — | 4.49 | 332.36 |

These are local observations. Build and runtime vary with the toolchain, machine, and system load.

Kyna and Rust build native executables. Lua builds bytecode, and C++ timing reuses an existing executable. The error suite reports which cases fail during checking or execution. It covers Kyna, Rust, and Lua. See the [benchmark guide](tools/benchmark/README.md) for the Rust workload suite, published benchmarks, and native geometry and GUI measurements.

## The language

```kyna
fn greet(name: str): str {
    return "Hello, " + name;
}

var visits: int = 1;
visits = visits + 1;

const audience = if (visits > 1) {
    "returning visitor"
} else {
    "new visitor"
};

console.log(greet("Kyna"), audience);
```

Kyna includes:

- inferred or explicit static types, with nullable types written as `T?`;
- mutable `var` and immutable `const` bindings;
- arrays, objects, functions, closures, classes, and structural interfaces;
- modules with explicit exports;
- exhaustive `match`, `switch`, and typed error handling;
- HIR and MIR inspection, native executables, and an interactive evaluator.

Runnable examples live in [`examples/language/`](examples/language/). For the
complete syntax and behavior, read the [language specification](docs/language-spec.md).

## CLI

| Command | Purpose |
| --- | --- |
| `ky new` / `ky init` | Create a project from a template |
| `ky run` | Run a source file or project |
| `ky build` | Compile a standalone native executable |
| `ky check` | Type-check without running |
| `ky fmt` | Format source code |
| `ky dev` / `ky serve` | Develop or serve an HTTP backend |
| `ky repl` | Open the interactive shell |
| `ky doctor` | Check the installation and environment |
| `ky tokens`, `ast`, `hir`, `mir` | Inspect compiler stages |

`ky hello.kyna` is shorthand for `ky run hello.kyna`.

## Build the Rust compiler from source

The workspace builds the compiler and SDK with Cargo. Building a Kyna program requires Rust, Cargo, and the platform linker on the development machine. A compiled program runs as a native executable. GUI programs use the Rust egui/eframe backend on desktop and Android.

```sh
git clone https://github.com/qentrah/Kyna.git
cd Kyna
cargo build --release --locked -p ky
cargo test --workspace --locked
target/release/ky build examples/hello.kyna -o hello
./hello
```

On Windows use `target\release\ky.exe` and name the executable `hello.exe`. The Cargo workspace contains the compiler, SDK, CLI, and runtime, plus crates for GUI, scientific computing, and host services. The previous compiler is available at Git revision `fc361b3`. Recorded compatibility checks run against the Rust CLI. See the [migration plan](docs/plans/rust-native-compiler.md) and [Android build guide](docs/android.md) for branch coverage and verification.

See [CONTRIBUTING.md](CONTRIBUTING.md) before changing the compiler or adding a
language feature.

## Documentation

- [Language specification](docs/language-spec.md)
- [Type system](docs/type-system.md)
- [Compiler architecture](docs/architecture.md)
- [Runtime](docs/runtime.md)
- [Standard library](docs/stdlib.md)
- [Libraries and native bindings](docs/libraries.md)
- [Repository generation and app icons](docs/repository-generation.md)
- [Applications built with Kyna](docs/built-with-kyna.md)
- [Kyna Music desktop application](https://github.com/qentrah/kyna-music)
- [Safety upgrade status](docs/safety-upgrade-status.md)
- [Installation and releases](docs/distribution.md)
- [Security](SECURITY.md)

The documentation website uses [Qentrah's current theme](https://qentrah.com/).

Created and maintained by Ahmed Mansour with help from open-source contributors
and coding agents.

Kyna is available under the [MIT License](LICENSE).

## Project links

[Source](https://github.com/qentrah/Kyna) · [Issues](https://github.com/qentrah/Kyna/issues) · [Public project directory](https://github.com/qentrah/.github/blob/main/profile/PROJECTS.md)
