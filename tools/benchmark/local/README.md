# Local language benchmarks

Run `make bench` in the worktree before an edit to establish a baseline. After the edit the same command rebuilds the CLI and runs the affected workloads. `make bench-watch` polls for saved changes every two seconds until interrupted. It measures the initial state if needed, coalesces saves between polls and follows changes made during a run. `make bench-all` repeats every workload even on an unchanged tree. Python 3.9+, Git and the workspace Rust toolchain are required.

The runner fingerprints tracked and non-ignored untracked files under the crates, Cargo configuration, manifests, lockfile, templates, tests, benchmark programs and runner. A deletion counts as a change. Backend edits select native build and execution. Evaluator edits select interactive sessions. Host crate edits select their host probe and core native smoke benchmark. Other language inputs select all workloads because they can affect multiple stages.

| Workload | Measurement and correctness check |
| --- | --- |
| Module and type checking | CLI check phase for the existing type-heavy multi-module fixture, with successful diagnostics status |
| Native compilation | CLI check and native-build phase timings for the prime-count program, including Rust emission and compilation in the build phase |
| Native execution | Time the first launch of each fresh executable and its immediate repeat separately. Both must print 5133 |
| Interactive and host sessions | Launch a fresh REPL, submit arithmetic, IP parsing, geometry orientation or headless widget operations, and verify the printed value. Timings include process launch and session setup. |

[Issue #73](https://github.com/qentrah/Kyna/issues/73) introduced three separate series. The first two, `native/v2/first-launch` and `native/v2/repeat-launch`, include process creation, calculation and output. A fresh path does not guarantee cold OS caches. The third, `native/v2/kernel-16`, measures 16 prime counts inside one process with Kyna’s monotonic nanosecond clock. The inclusive limits run from 50,000 through 50,015 and the sum must equal 82,128. The runner builds this separate kernel once during warmup. Its time excludes launch, compilation and printing. Changing to v2 resets the old baseline.

The debug CLI is rebuilt before measurement. Each workload gets one warmup and three measured samples with normal local caches. Times are elapsed wall time. Use the domain-specific HTTP or native suites for sustained throughput, GUI rendering or deeper attribution. A host smoke check exercises one API in a fresh session.

Open `target/local-bench/report.html` to see the current and previous medians. The accompanying `latest.json` stores sample timings, machine and toolchain, source hashes, changed paths and CLI digest. The first run establishes a baseline. Updating the fixtures, runner or recorded machine/toolchain context starts a new comparison. Each metric compares to its own most recent measurement. A worktree-local lock serializes these runs. A failed benchmark leaves the last successful measurements in place.

For a suspected regression, rerun the full suite under the same load. Use a paired before/after run to confirm the change before adjusting language code.

The report flags a phase when every new sample is slower or faster than every previous sample. Overlapping ranges are shown explicitly. These flags guide investigation and do not establish causality.
