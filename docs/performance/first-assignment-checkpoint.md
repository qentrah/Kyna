# First-assignment checking measurements

The baseline was commit `d2fc07d`. Both binaries were default-feature debug
builds with debug symbols and incremental compilation disabled, built with
Rust 1.98.1 on an Apple M4 running macOS 27.2.1.

Each run used `ky check <source> --metrics-file <path>`. The table reports
the median and range of the CLI's `check` phase and median peak RSS from
`/usr/bin/time -l`. Each binary had three warmups and eleven measured runs
per workload. Runs alternated order and each binary reused its own export
cache.

| Workload | Baseline check | First-assignment check | Baseline RSS | First-assignment RSS |
| --- | ---: | ---: | ---: | ---: |
| Existing linked `type_heavy.kyna` | 16.23 ms (16.05–16.47) | 16.10 ms (16.00–16.34) | 16.42 MiB | 16.42 MiB |
| 2,000 bindings with one update each | 16.47 ms (16.39–17.05) | 16.18 ms (15.97–16.41) | 18.73 MiB | 18.38 MiB |

The linked workload used identical source for both binaries. The generated
workload repeated `var count0 = 0; count0 = count0 + 1;` with distinct names
and integer initializers from 0 to 1999. The first-assignment run omitted
`var`, so that row also includes the effect of the smaller token stream.
