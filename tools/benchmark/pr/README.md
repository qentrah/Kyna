# Comparing every pull request

From a clean implementation commit, fetch the target branch and run the following on an idle Unix host. The script defaults to `origin/main`. It needs Python 3.12 or newer, Pillow 11 or 12, Node 22 or newer, Git, Cargo, Rust with `wasm32-unknown-unknown`, and a desktop session. On Linux prefix the comparison with `xvfb-run -a`.

```sh
git fetch origin main
bash tools/benchmark/pr/compare.sh origin/main
python3 -B tests/tooling/verify_isolation.py
```

Set `KYNA_LABS` to a trusted local Kyna Labs checkout with the prepared digits dataset to include the algorithm and training comparisons. The adapter loads the checkout's Python reference functions and fingerprints its inputs. CI only needs this repository. Keep extra fixtures and datasets outside the compiler.

The shell script exports the target commit to a temporary directory and builds both release CLIs from their own lockfiles. Separate temporary host caches keep the generated projects independent. Both binaries use the PR's workload files and expected outputs. Each CLI launch includes a small shell wrapper for cache selection. Run the suite again after changing the implementation or updating the base.

## Coverage

- All top-level CLI fixtures run in both checking and build-and-run modes. Each has a Rust or saved output oracle. Record wall time and peak RSS where the system time utility supports it.
- All local benchmark groups run with both release CLIs, including type checks, native compiler phases, first and repeat launches, the prime kernel and REPL sessions for arithmetic, services, science and GUI.
- Native runs include the fixed-output control programs, three game sizes, spectral norm, n-body and fannkuch at both standard sizes, plus the four integer operations.
- Text, collections, typed arrays, compiler layouts and the Wasm wave simulation use the existing checked harnesses. HTTP includes direct and saved responses and one- and three-client loopback forwarding for 2-byte and 128 KiB bodies. Geometry and real window tests check output before reporting times.
- Optional Labs runs cover fourteen algorithms, training, fine-tuning and inference. They verify classification counts, losses and model weights. Specialized experiments such as the external database, new scene exports and incremental uploads have separate checks. Keep them in the [inventory](../INVENTORY.md) and include feature-specific results where applicable. A missing baseline API cannot supply a valid speed ratio.

## Review and publication

Review `target/pr-comparison/README.md` and the two PNGs. Values are per-operation or per-workload medians. The HTTP CPU number divides child process time, including startup and warmup, by measured request count. Geometric means summarize ratios within a group. Individual rows decide the check. A 10% or larger median slowdown with all candidate samples above all base samples fails. Overlapping ranges beyond ±10% get a review flag. These rules are screening heuristics. A small slowdown or noisy result can still matter. Repeat questionable measurements and investigate their cause.

CI builds the exact PR head and target SHAs, writes the comparison to the job summary and uploads the raw data, Markdown and PNGs even when the regression gate fails. An interrupted run only has partial data. Never publish it as complete. CI has read-only repository access. The PR author embeds the checked-in charts using raw GitHub URLs pinned to the report commit. This keeps publication independent of temporary artifact retention.

To redraw a saved report, run `python3 -B tools/benchmark/pr/report.py DIRECTORY`. Use `--gate` to apply the same failure policy.
