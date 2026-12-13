# HTTP proxy comparison

See the [isolated workers and direct text results](workers-m4/README.md) for the latest measurements.

Run from the repository root on Unix with Python 3, Cargo and Go installed.

```sh
python3 tools/benchmark/http_compare/compare.py target/debug/ky target/http.json
python3 tools/benchmark/http_compare/chart.py target/http.json target/http.html
```

The runner builds the workspace debug CLI and confirms its identity. It records Git revision and dirty state, generated Kyna source, profiles, CLI and executable SHA-256 digests, tool versions and invocation. Run on a clean checkout with output under target. Keep [historical data](REPORT.md) separate because it included unpublished runtime changes ([#68](https://github.com/qentrah/Kyna/issues/68)).

The default six rounds rotate through every order. Use `--rounds 1` for smoke testing or `--baseline path/to/older/ky` for alternating paired Kyna runs ([#66](https://github.com/qentrah/Kyna/issues/66)). Each binary serves local and forwarded 2-byte and 128 KiB payloads. One or three closed-loop clients each warm up 20 times, then open a fresh downstream connection per request. Each response must match in full. Sequential forwarding must reuse its upstream socket. Three clients can add at most two connections after warmup. Any failure aborts the report.

Rust has three handler workers, Go limits active handlers to three and Kyna dispatches one at a time by default. Pass `--workers 3` to use three isolated native workers. The driver admits at most three requests across all implementations. Metrics include throughput, p95 and p99 end-to-end latency and child CPU including startup and warmup. CPU excludes the driver and upstream. A separate probe holds the first upstream response for about 100 ms and releases the second at 50 ms. It measures upstream waits and checks whether the second request and health complete before the first release. Health latency includes queueing, socket and handler time. Scheduler time alone is unavailable. See [#67](https://github.com/qentrah/Kyna/issues/67) and [#60](https://github.com/qentrah/Kyna/issues/60).

## Recorded run on Apple M4

The [clean checkout](clean-m4.json) at 21ad606 completed 144 trials. The [paired run](paired-m4.json) completed 96 more against a debug CLI built before the service changes at 1a145dc. Commands in the archived JSON use repository-relative paths. Both used a shared Cargo target cache.

For sequential 2-byte responses, the paired median moved from 6,516 to 6,511 requests/s. Server CPU moved from 55.02 to 55.18 ms per trial. Sequential 128 KiB forwarding moved from 4,546 to 4,573 requests/s. These results show no clear tiny-response gain. In the separate three-server comparison Kyna’s health request took 106 ms with a 100 ms upstream hold. Neither the second response nor the health request completed before release. The host still serializes callbacks.

## Response conversion and wire time

Compare builds from `65b3f5d` and `c781a5c` with the same [Kyna fixture](response.ky). The second build moves the body and headers into the result and skips creation of a Kyna options object for plain fetch calls.

```sh
"$BEFORE" build tools/benchmark/http_compare/response.ky -o target/old
"$AFTER" build tools/benchmark/http_compare/response.ky -o target/new
python3 tools/benchmark/http_compare/response.py target/old target/new
python3 -B tools/benchmark/http_compare/compare.py target/debug/ky target/paired.json --baseline "$BEFORE"
```

The [mock response run](response-m4.json) alternates six processes per build. Each process discards three warmups and measures ten batches of 10,000 fetches, checking the status, URL, success flag and full text. The median of process medians fell from 1,542 to 1,385 ns per fetch on Apple M4. This excludes sockets.

The [loopback run](move-m4.json) used 96 trials after the workspace tests finished. Medians below cover six trials per build per row. CPU includes startup and warmup. The 2-byte and 128 KiB sequential trials used 1,000 and 256 measured requests respectively.

| Forwarded bytes | Clients | Before req/s | After req/s | Before CPU ms | After CPU ms | Before p95 ms | After p95 ms |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 1 | 6,684 | 6,674 | 55.49 | 54.93 | 0.162 | 0.164 |
| 2 | 3 | 9,543 | 9,607 | 54.14 | 53.28 | 0.389 | 0.387 |
| 131,072 | 1 | 4,744 | 4,782 | 35.49 | 34.47 | 0.224 | 0.224 |
| 131,072 | 3 | 6,534 | 6,699 | 39.18 | 37.90 | 0.486 | 0.511 |

There is no clear sequential throughput gain for tiny responses. The three-client large response run also has a higher p95. An earlier run overlapping other test work showed mixed directions across workloads. The slow upstream probe still delayed health by 106 ms. The current listener executes handlers on one thread with shared Kyna state. The runtime does not enforce its own bounded queue or support graceful draining at shutdown.

## Queued health requests and shutdown

Run `python3 tools/benchmark/http_compare/scheduling.py target/debug/ky` on Unix. The fixture holds a real fetch at a loopback upstream while 1, 4 or 16 health requests connect and send their headers. The client peeks for response bytes before releasing the fetch and validates all replies after release. The pending count describes the workload. It does not measure the kernel's backlog limit.

Across [nine Apple M4 trials](scheduling-m4.json), none of the 63 health replies started during the hold. Median time from release to reading all replies was 582, 526 and 835 microseconds respectively. In a separate shutdown probe, SIGTERM disconnected both the slow request and the queued health request. The process exited on signal 15. These observations confirm [#60](https://github.com/qentrah/Kyna/issues/60). A concurrent design needs to isolate mutable runtime globals or resume callbacks on their owning thread while preserving middleware order.
