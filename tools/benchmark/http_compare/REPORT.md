# Native HTTP forwarding results

![Throughput, tail latency and process CPU for Kyna, Rust and Go on small and large buffered replies](comparison.png)

| Reply | Server | Requests/s ↑ | p95 latency (ms) ↓ | Server CPU (ms) ↓ |
|---|---|---:|---:|---:|
| 2 bytes | Kyna | 5,926 | 0.206 | 71.8 |
| 2 bytes | Rust | 7,213 | 0.163 | 33.0 |
| 2 bytes | Go | 6,456 | 0.182 | 84.6 |
| 128 KiB | Kyna | 4,613 | 0.258 | 31.5 |
| 128 KiB | Rust | 4,769 | 0.243 | 26.3 |
| 128 KiB | Go | 3,941 | 0.358 | 76.8 |

Kyna's tiny-reply throughput trailed Rust by 18% and Go by 8%. Kyna used about twice Rust’s process CPU on this workload. With a large reply Kyna trailed Rust throughput by 3% and exceeded Go throughput by 17%. These gaps describe the tested implementations. The measurements do not isolate a particular runtime operation.

The experiment ran on an Apple M4 with macOS 27.2.1. The native Kyna executable came from an uncommitted scheduling and connection-reuse worktree based on `4ceb5c7`. The recorded hash identifies the debug CLI that built it. Reproducing the Kyna row requires a native runtime with upstream connection reuse. The historical worktree patch and generated executable digest were not archived with the samples.

Six runs per server and payload used every order permutation. Each run opened fresh downstream connections sequentially, after twenty warmups, for 1,000 tiny or 256 large replies. Throughput and p95 include the Python driver and upstream. CPU covers the server child from launch through exit. Each column is the median of its run-level statistic. Concurrent serving, stage-level CPU and scheduler wait are outside this comparison. See the [individual runs](results.json) and [reproduction instructions](README.md).
