# Incremental service builds on Apple M4

For a program using Kyna services, such as JSON or HTTP, enable incremental compilation in the environment of the CLI or SDK process. For example, from the repository root on a Unix host run

```sh
KYNA_INCREMENTAL=1 ky build tools/benchmark/todo/tasks.ky -o tasks
```

Keep the variable set while editing and rebuilding. Only the value `1` enables this option. The compiler passes an incremental directory to rustc for the generated binary. It keeps dependency compilation under Cargo's existing settings. Standalone, GUI and science builds use their usual paths. This option does not cache Kyna parsing or type checking.

The directory is `kyna-server-project/target/kyna-incremental` under the native cache root. Kyna uses `CARGO_TARGET_DIR` when supplied. Otherwise it uses `kyna/native-gui` under `XDG_CACHE_HOME`, `LOCALAPPDATA` or `$HOME/.cache` in that order. A single application cache is shared within this root. Kyna holds its existing build lock until it has copied the executable. For separate projects use separate target directories if switching applications causes cache churn.

## Measurements

[Raw samples](incremental-services-m4.json) use a single release CLI on macOS arm64 with warm dependencies. After one warmup per mode, the median time to rebuild the digit classifier was **925.1 ms by default and 819.9 ms with incremental compilation**, an 11.4% reduction. The incremental build finished first in all eight pairs. The cache occupied about 28 MiB in a separate run of this classifier. Creating the cache adds work on the first build. The measured savings describe a series of small edits to one application.

The runner changes the learning rate seven times, then restores it. It alternates build order and requires a freshly linked artifact with a matching SHA-256 after every edit. It checks that both modes produce identical counts of correct predictions, losses and serialized parameters. The final model must match the stored checkpoint. A separate CLI regression test edits an imported module while switching compilation modes.

| Phase | Default median (ms) | Incremental median (ms) |
|---|---:|---:|
| Training | 27.249 | 27.242 |
| Tuning | 10.884 | 10.863 |
| Inference | 11.911 | 11.838 |

Runtime measurements use 12 alternating pairs after warmup on the restored program. To reproduce the experiment, use Kyna Labs revision `5f2f369` with the digit data prepared. Set an exclusive absolute `CARGO_TARGET_DIR` and run `python3 incremental.py /path/to/ky` from the neural variants directory. The raw report labels default builds as `before` and incremental builds as `after`. Trial -1 is warmup.

The implementation delegates reuse to [rustc's query system](https://rustc-dev-guide.rust-lang.org/queries/incremental-compilation.html). [Smits, Konat and Visser](https://arxiv.org/abs/2002.06183) discuss ways to combine incremental and conventional compilation.
