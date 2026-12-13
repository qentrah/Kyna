# ![Kyna](docs/assets/kyna-masthead.svg)

Kyna is a statically typed language for scripts, HTTP services, and native applications. The compiler checks your code and translates it to Rust. You can also export selected functions as a WebAssembly library and call them from a browser.

[Quick start](#quick-start) · [WebAssembly demos](#webassembly-demos) · [Benchmarks](#benchmarks) · [Language guide](docs/language-spec.md) · [VS Code](https://marketplace.visualstudio.com/items?itemName=kyna-lang.kyna-language-support)

## Quick start

Install the current CLI from source with Rust, Cargo, and a system linker.

```sh
git clone https://github.com/qentrah/Kyna.git
cd Kyna
cargo install --path crates/ky --locked
ky run examples/match.kyna
```

The [example](examples/match.kyna) prints `one`. Every branch returns a string, and `_` handles all remaining integers.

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

To start a project, run these commands in the directory where you keep your work.

```sh
ky new hello --template minimal
cd hello
ky check
ky run
```

Edit `src/main.kyna` and run `ky run` again. For an HTTP service, use `ky new api --template backend`, then run `ky dev` inside `api` to restart the server on save.

| To | Run |
| --- | --- |
| Try expressions interactively | `ky repl` |
| Check a file without running it | `ky check app.ky` |
| Build a native executable | `ky build app.ky -o app` |
| Format a file | `ky fmt src/main.kyna` |

The [npm preview](docs/distribution.md) packages the earlier bytecode compiler. Use the source build above for the native compiler and experimental WebAssembly target.

## WebAssembly demos

[Download the offline collection](docs/experiments/kyna-offline.zip), extract it, and open **index.html**. The 3D scenes need WebGL 2. You can also watch the recordings below.

| [Swell Lab](docs/experiments/swell.mp4) | [Skyrail](docs/experiments/skyrail.mp4) |
| --- | --- |
| [![Spheres floating on crossing waves](docs/experiments/swell.jpg)](docs/experiments/swell.mp4) | [![Skyrail obstacle course above the clouds](docs/experiments/skyrail.jpg)](docs/experiments/skyrail.mp4) |
| Drop up to 1,024 spheres and compare their motion with the local water level. | Collect ten rings on a course driven by the same Kyna simulation on native and Wasm targets. |

Kyna handles the simulation. The browser handles input and rendering. The archive also includes a [simultaneous impact test](docs/experiments/basin.mp4), a [dam-break simulation](docs/experiments/channel.mp4), and a recorded wave trace.

[Build a Wasm library](docs/webassembly.md) · [Demo guide and checksums](docs/experiments/README.md)

## Benchmarks

These are median times from alternating runs on an Apple M4. Each row compares two Kyna implementations on the same workload. The linked reports identify the revisions, timing boundaries, and raw samples. Lower is faster.

| Workload | Before | After | Time change |
| --- | ---: | ---: | ---: |
| [Check 2,500 distinct record layouts](docs/performance/typed-arrays-m4.md) | 14.647 ms | 1.590 ms | −89.1% |
| [Check 2,500 copies of one layout](docs/performance/typed-arrays-m4.md) | 1.530 ms | 1.545 ms | +0.9% |
| [Check 2,000 interfaces and matching objects](docs/performance/typed-arrays-m4.md) | 10.457 ms | 2.378 ms | −77.3% |
| [Update 4,096 floats 2,000 times, native](docs/performance/typed-arrays-m4.md) | 28.930 ms | 21.217 ms | −26.7% |
| [Update 4,096 floats 2,000 times, Wasm](docs/performance/typed-arrays-m4.md) | 44.022 ms | 34.421 ms | −21.8% |
| [Update a point and check orientation](tools/benchmark/geometry/README.md) | 58.834 ns | 14.821 ns | −74.8% |

The checker now indexes distinct layouts. Repeated copies already matched the first entry, and that control showed little change. Native float timings include process startup and output. The Wasm timer covers one call after instantiation. The geometry test includes Kyna’s coordinate checks. Direct Rust measured 1.224 ns per update and call.

### Browser simulation

In a [66-second Swell Lab run](docs/experiments/swell-m4.json), 1,024 spheres dropped together into high swell. No frame interval exceeded 25 ms. Over the last 3,600 frames, the 95th percentile was **17.4 ms per frame** and **1.0 ms for physics**. Ego Browser rendered at 1260 × 769 on the M4. The display capped this run near 60 FPS.

### Training and rebuilds

The [digit classifier](docs/performance/neural-training-m4.md) trained in **27.224 ms**, down from **30.921 ms** over 12 alternating pairs. Inference took 11.933 ms, up from 11.874 ms. Kyna performed the forward and backward passes. The runner checked the results against NumPy and excluded compilation, loading, and serialization.

In a [separate rebuild test](docs/performance/incremental-services-m4.md), setting `KYNA_INCREMENTAL=1` reduced median rebuild time from **925.1 ms to 819.9 ms** across eight paired edits with warm dependencies. This option applies to service applications. Creating the cache can make the first build slower.

<details>
<summary>Compare integer arithmetic with Rust and Lua</summary>

Millions of operations per second on Apple M4. Higher is faster. Each run performs eight million iterations and verifies a checksum. The medians include startup, loop control, and checksum work.

| Operation | Kyna | Rust | Lua 5.4 |
| --- | ---: | ---: | ---: |
| Addition | 427.5 | 493.5 | 77.9 |
| Subtraction | 434.1 | 484.4 | 77.0 |
| Multiplication | 351.2 | 332.8 | 71.3 |
| Remainder | 189.4 | 183.0 | 80.0 |

[Raw samples](docs/performance/integer-arithmetic-apple-m4.json) · [Source and runner](tools/benchmark/arithmetic/)

</details>

[All benchmarks](tools/benchmark/INVENTORY.md) · [Reproduction guide](tools/benchmark/README.md) · [Queues](docs/performance/collections-m4.md) · [UTF-8 text](docs/performance/text-runtime-m4.md)

## Documentation

| Topic | Guides |
| --- | --- |
| Language | [Examples](examples/language/) · [Types](docs/type-system.md) · [Arrays](docs/arrays.md) · [Modules](docs/modules.md) · [Standard library](docs/stdlib.md) |
| Applications | [Project templates](docs/projects.md) · [HTTP and JSON](docs/networking.md) · [Native libraries](docs/libraries.md) · [Android](docs/android.md) |
| Tooling | [VS Code](editors/vscode-kyna/README.md) · [Diagnostics](docs/diagnostics.md) · [Compiler architecture](docs/architecture.md) · [Agent map](docs/agent-map.md) |
| Contributing | [Development guide](CONTRIBUTING.md) · [Tests](docs/testing.md) · [Roadmap](ROADMAP.md) · [Security](SECURITY.md) · [Releases](https://github.com/qentrah/Kyna/releases) |

Created and maintained by Ahmed Mansour with help from open-source contributors and coding agents. [MIT license](LICENSE)
