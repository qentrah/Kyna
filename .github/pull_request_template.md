## What changed?

<!-- Describe the user-visible behavior and the domain module(s) changed. -->

## Verification

- [ ] `cargo build --locked -p ky`
- [ ] `cargo test --workspace --locked`
- [ ] `git diff --check`
- [ ] Documentation/examples updated when behavior or syntax changed

## Compatibility and security

<!-- Note diagnostic-code, Rust SDK, module-resolution, or capability-boundary changes. -->

## Performance and isolation

- [ ] Run [the full PR comparison](https://github.com/qentrah/Kyna/blob/main/tools/benchmark/pr/README.md) against the updated target branch and verify isolated runtime builds.
- [ ] Identify both measured commits, describe regressions and record new or unsupported workloads.
- [ ] Embed the group and individual-change PNGs below. Link the table and raw samples.

<!-- Replace each path with the committed report path on this branch. -->
<!-- ![Benchmark groups](https://raw.githubusercontent.com/qentrah/Kyna/REPORT_COMMIT/docs/performance/pr/NAME/groups.png) -->
<!-- ![Individual changes](https://raw.githubusercontent.com/qentrah/Kyna/REPORT_COMMIT/docs/performance/pr/NAME/changes.png) -->
