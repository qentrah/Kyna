# ![Kyna](docs/assets/kyna-masthead.svg)

Kyna is a statically typed programming language for scripts, HTTP services and native applications. The `ky` CLI checks your code and compiles it through Rust. Its experimental WebAssembly target lets you call Kyna functions from a browser.

[Quick start](#quick-start) · [HTTP service](#start-an-http-service) · [WebAssembly demos](#webassembly-demos) · [Benchmarks](#benchmarks) · [Documentation](#documentation)

## Quick start

Install the native CLI from source. You’ll need Git, Rust, Cargo and a system linker.

```sh
git clone https://github.com/qentrah/Kyna.git
cd Kyna
cargo install --path crates/ky --locked
ky run examples/http_status.kyna
```

The [HTTP status example](examples/http_status.kyna) prints `Not Found`. Change `404` in the last line to `200` and run it again to see `OK`. The `_` branch handles any other code.

```kyna
fn describeStatus(code: int): str {
    return match (code) {
        200 => "OK";
        404 => "Not Found";
        _ => "Other status";
    };
}

print(describeStatus(404));
```

### Create a project

From the directory where you keep your projects, run the following commands.

```sh
ky new hello --template minimal
cd hello
ky check
ky run
```

You should see `Hello, Kyna`. Edit `src/main.kyna` and run `ky run` again.

| Task | Command |
| --- | --- |
| Try an expression | `ky repl` |
| Check a file | `ky check src/main.kyna` |
| Format a file | `ky fmt src/main.kyna` |
| Build a native executable | `ky build src/main.kyna -o hello` |

See the [project guide](docs/projects.md) for existing directories and the [distribution guide](docs/distribution.md) for preview packages.

## Start an HTTP service

In a new terminal, start from your projects directory.

```sh
ky new api --template backend
cd api
ky dev
```

Open [the health endpoint](http://127.0.0.1:3000/health). It returns `{"status":"ok"}`. Edit `src/routes/health.kyna` and save. The development server checks the change before restarting. Press `Ctrl+C` to stop it.

[Routes and middleware](docs/projects.md) · [HTTP and JSON](docs/networking.md)

## WebAssembly demos

[Download the offline demos](docs/experiments/kyna-offline.zip), extract the archive and open `index.html` in a browser with WebGL 2. Kyna runs the simulation. The browser handles input and rendering.

| [Swell Lab · video](docs/experiments/swell.mp4) | [Skyrail · video](docs/experiments/skyrail.mp4) |
| --- | --- |
| [![Spheres floating on crossing waves](docs/experiments/swell.jpg)](docs/experiments/swell.mp4) | [![Skyrail obstacle course above the clouds](docs/experiments/skyrail.jpg)](docs/experiments/skyrail.mp4) |
| Drop up to 1,024 spheres into moving water. | Collect ten rings on a floating obstacle course. |

[Build a Wasm library](docs/webassembly.md) · [More demos and checksums](docs/experiments/README.md)

## Benchmarks

These Apple M4 measurements compare earlier and later Kyna implementations. Each row shows median elapsed time for the same workload. Lower is faster. The linked reports identify the revisions and explain what each timer includes.

| Workload | Before | After |
| --- | ---: | ---: |
| [Check 2,500 distinct record layouts](docs/performance/typed-arrays-m4.md) | 14.647 ms | 1.590 ms |
| [Check 2,500 copies of one layout](docs/performance/typed-arrays-m4.md) | 1.530 ms | 1.545 ms |
| [Update 4,096 floats 2,000 times in a native program](docs/performance/typed-arrays-m4.md) | 28.930 ms | 21.217 ms |
| [Train a digit classifier](docs/performance/neural-training-m4.md) | 30.921 ms | 27.224 ms |
| [Run inference with the classifier](docs/performance/neural-training-m4.md) | 11.874 ms | 11.933 ms |

Indexing helped most when the checker saw many distinct layouts. Repeated layouts changed little. The classifier timings exclude compilation and data loading.

[All workloads](tools/benchmark/INVENTORY.md) · [Reproduce the benchmarks](tools/benchmark/README.md) · [Integer arithmetic](tools/benchmark/arithmetic/) · [Service rebuilds](docs/performance/incremental-services-m4.md)

## Documentation

[Language guide](docs/language-spec.md) · [VS Code extension](https://marketplace.visualstudio.com/items?itemName=kyna-lang.kyna-language-support) · [Writing guide](docs/writing-guide.md)

| Topic | Guides |
| --- | --- |
| Language | [Examples](examples/language/) · [Types](docs/type-system.md) · [Arrays](docs/arrays.md) · [Modules](docs/modules.md) · [Standard library](docs/stdlib.md) |
| Applications | [Project templates](docs/projects.md) · [HTTP and JSON](docs/networking.md) · [Native libraries](docs/libraries.md) · [Android](docs/android.md) |
| Tooling | [VS Code](editors/vscode-kyna/README.md) · [Diagnostics](docs/diagnostics.md) · [Compiler architecture](docs/architecture.md) · [Agent map](docs/agent-map.md) |
| Contributing | [Development guide](CONTRIBUTING.md) · [Tests](docs/testing.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md) · [Releases](https://github.com/qentrah/Kyna/releases) |

Created and maintained by Ahmed Mansour with help from open-source contributors and coding agents. [MIT license](LICENSE)
