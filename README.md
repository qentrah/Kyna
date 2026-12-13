# ![Kyna](docs/assets/kyna-masthead.svg)

Kyna is a statically typed language for numerical computing and back-end services. You can write a calculation in Kyna, call it from an HTTP handler, and compile the whole service into a native executable.

The compiler checks your types and generates Rust. The Rust toolchain builds the executable with the Kyna runtime and the libraries your program uses. Kyna checks integer arithmetic for overflow and reports the source location of a failing operation. For some loops that append a range of integers, the compiler can reserve array storage up front. [How the compiler works](docs/architecture.md)

- **Mathematics.** Compute a [convex hull](examples/native/apps/hull.ky), measure the volume of a [3D mesh](examples/native/apps/mesh.ky), or [fit a line and predict new values](examples/native/apps/regression.ky). Kyna’s scientific library implements these operations in Rust.
- **Back-end services.** Define routes and middleware in Kyna with the [HTTP service template](templates/backend/). Use [SQLite transactions](examples/backend/sqlite.kyna) or [PostgreSQL queries](examples/backend/postgres_crud.kyna) to store and retrieve data. The Rust service library handles sockets and HTTP parsing.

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

### Create a Kyna project

From the checkout, install the CLI you just built.

```sh
cargo install --path crates/ky --locked
ky create hello --template default
cd hello
ky check
ky run
```

The starter prints `Hello, Kyna`. In VS Code, choose **File → Open Folder** and select `hello`. Edit `src/main.kyna` and run `ky run` again from the integrated terminal. For an HTTP service, run `ky create hello-api --template backend`. Omit `--template` for an interactive choice. [Project guide](docs/projects.md)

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
- **Functions and modules.** Use `include os;` for a standard namespace or `include "./helpers.kyna" as helpers;` for a local library. Pass a typed arrow function as a callback or share an interface with `import type`. [Runnable examples](examples/language/) · [Modules](docs/modules.md)
- **Projects.** Start with the `minimal` or `backend` template. Use `ky check` to check a project, `ky run` to execute it, and `ky dev` to watch an HTTP service as you edit. [Project guide](docs/projects.md)
- **Compiler inspection.** Use `ky tokens`, `ky ast`, `ky hir`, or `ky mir` on a source file to see how the compiler processes it. Use `ky repl` to try expressions interactively. [Compiler architecture](docs/architecture.md)

## Benchmarks

### Native performance on Apple M4

Kyna, Rust, and Zig each ran about 265 million integer remainder operations per second in the same checksum loop. Rust and Zig were faster at addition. In a separate geometry test, direct Rust took 0.60 ms to evaluate 500,000 point orientations. Kyna took 3.22 ms for the same loop.

| Workload | Kyna | Rust | Zig |
| --- | ---: | ---: | ---: |
| Integer addition, million operations/s | 681 | 807 | 994 |
| Integer multiplication, million operations/s | 495 | 515 | 516 |
| Integer remainder, million operations/s | 265.42 | 265.40 | 265.73 |
| Count primes through one million, ms | 41.01 | — | 41.83 |
| Simulate 32,768 actors for 240 frames, ms | 21.99 | — | 24.73 |
| Simulate 1,024 actors for 240 frames, ms | 2.05 | — | 1.99 |

Higher rates and lower times are better. The table shows medians of 12 runs including process startup. A dash means the suite had no matching measurement. The arithmetic loops include checksum and loop overhead. Kyna kept integer checks enabled. [Platform results and raw samples](docs/performance/platform-m4/README.md) · [Geometry measurements](docs/performance/review-m4/README.md#geometry)

**Build time.** With warm caches, the prime counter built in 107 ms with Kyna and 142 ms with Zig. Programs that use the science or service libraries build through Cargo and were outside this comparison. [First and repeat builds](docs/performance/zig-apple-m4.md)

**HTTP performance.** With eight workers and eight local clients reusing HTTP/1.1 connections on Apple M4, Kyna served 89,926 health checks/s, Go 86,023 and Rust 92,219. For 64 KiB echoes, Kyna served 23,535 requests/s, Go 18,634 and Rust 23,238. In these 2,000-request batches Kyna used less CPU than Go and more than Rust. [Throughput, p95 latency and CPU time](tools/benchmark/http/README.md) · [Workers and streaming](docs/networking.md#http-server-workers-and-streaming) · [Compiler, runtime and GC findings](docs/issue-checklist.md)

### Earlier integer arithmetic benchmark

The Apple M4 benchmark evaluates one designated integer expression per iteration. Each program performs 8,000,000 additions, subtractions, multiplications, or remainders per run. A running checksum determines the next operand and must match an independent reference. Rates include process startup, loop control, and checksum work.

![Measured integer operation throughput for Kyna and reference languages; numeric results follow.](docs/assets/integer-arithmetic-throughput.png)

**Millions of operations per second**, using the median elapsed time of six runs per language and operator.

| Integer operation | Kyna | Rust | Lua 5.4 |
| --- | ---: | ---: | ---: |
| Addition (`+`) | 427.5 | 493.5 | 77.9 |
| Subtraction (`-`) | 434.1 | 484.4 | 77.0 |
| Multiplication (`*`) | 351.2 | 332.8 | 71.3 |
| Remainder (`%`) | 189.4 | 183.0 | 80.0 |

[Raw arithmetic samples](docs/performance/integer-arithmetic-apple-m4.json) · [Benchmark sources and runner](tools/benchmark/arithmetic/)

**C++ comparison.** The available C++ timing covers a separate trial-division program. It evaluates the integer remainder `n % d` exactly 67,740,404 times while finding the 78,498 primes through one million. The measured rates were **1.12 billion remainders/s for Kyna**, **1.02 billion for Rust**, and **157 million for Lua**. Saved C++ samples from an earlier run on this machine give **1.39 billion/s**. All four use the same trial divisors and input. The older C++ timing was collected in a separate session. [Remainder samples and toolchains](docs/performance/integer-remainder-apple-m4.json)

<details>
<summary>Game simulation, build time, and type checking</summary>

The game benchmark moves 32,768 actors through a grid for 240 ticks and counts collisions. Every implementation must produce the same checksum. These charts show medians from one Apple M4 run, with four build samples and eight timed executions per configuration.

<p>
  <img src="docs/assets/benchmark-build.svg" width="406" alt="Build times in milliseconds. Kyna 530.69, Kyna with a cached runtime 374.61, Rust 256.05, and Lua bytecode 4.49.">
  <img src="docs/assets/benchmark-runtime.svg" width="406" alt="Runtime in milliseconds. Kyna 30.33, Kyna with a cached runtime 36.21, Rust 31.31, prebuilt C++ 30.00, and Lua 332.36.">
</p>

The native binaries built by Kyna and Rust and the saved C++ binary all ran the simulation in 30–37 ms. Reusing Kyna’s runtime library brought the median native build down from 531 to 375 ms. Lua compiled to bytecode and ran it in the interpreter. Execution timings include process startup.

| Toolchain | Check (ms) | Build (ms) | Run (ms) |
| --- | ---: | ---: | ---: |
| Kyna | 7.04 | 530.69 | 30.33 |
| Kyna with cached runtime | — | 374.61 | 36.21 |
| Rust | 52.61 | 256.05 | 31.31 |
| C++ (saved executable) | — | — | 30.00 |
| Lua 5.4.8 | — | 4.49 | 332.36 |

The check column measures `ky check` and Rust metadata compilation. A dash means the phase was unmeasured. The cached Kyna build reuses a prepared runtime library. The C++ executable was reused throughout.

[Recorded samples](docs/performance/game-apple-m4.json) · [Reproduce the benchmarks and diagnostic comparisons](tools/benchmark/README.md)

</details>

### To-do app benchmark

Five implementations add tasks, mark them complete, reopen some, and save the full list as JSON after each change. The chart shows median time over ten runs on an Apple M4, from process launch through the final reload and exit. Compilation and GUI rendering are excluded.

![Median elapsed time for 12 tasks and 120 tasks, respectively, in milliseconds. C++ 3.33 and 9.04, Rust 3.51 and 10.10, Kyna 4.72 and 13.14, Python 20.83 and 31.99, JavaScript 25.68 and 32.61.](docs/assets/todo-benchmark-apple-m4.png)

[Raw timings and runtime versions](tools/benchmark/todo/results.json) · [Reproduce the benchmark](tools/benchmark/README.md#to-do-app-workload)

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
