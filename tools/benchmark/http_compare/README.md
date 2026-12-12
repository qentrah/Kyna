# HTTP proxy comparison

Run from the repository root on Unix with Python 3, Cargo and Go installed.

```sh
python3 tools/benchmark/http_compare/compare.py target/debug/ky target/http.json
python3 tools/benchmark/http_compare/chart.py target/http.json target/http.html
```

The runner builds the workspace debug CLI and confirms its identity. It records Git revision and dirty state, generated Kyna source, profiles, CLI and executable SHA-256 digests, tool versions and invocation. Run on a clean checkout with output under target. Keep [historical data](REPORT.md) separate because it included unpublished runtime changes ([#68](https://github.com/qentrah/Kyna/issues/68)).

The default six rounds rotate through every order. Use `--rounds 1` for smoke testing or `--baseline path/to/older/ky` for alternating paired Kyna runs ([#66](https://github.com/qentrah/Kyna/issues/66)). Each binary serves local and forwarded 2-byte and 128 KiB payloads. One or three closed-loop clients each warm up 20 times, then open a fresh downstream connection per request. Each response must match in full. Sequential forwarding must reuse its upstream socket. Three clients can add at most two connections after warmup. Any failure aborts the report.

Rust has three handler workers, Go limits active handlers to three and Kyna dispatches one at a time. The driver admits at most three requests across all implementations. Metrics include throughput, p95 and p99 end-to-end latency and child CPU including startup and warmup. CPU excludes the driver and upstream. A separate probe holds the first upstream response for about 100 ms and releases the second at 50 ms. It measures upstream waits and checks whether the second request and health complete before the first release. Health latency includes queueing, socket and handler time. Scheduler time alone is unavailable. See [#67](https://github.com/qentrah/Kyna/issues/67) and [#60](https://github.com/qentrah/Kyna/issues/60).

## Recorded run on Apple M4

The [clean checkout](clean-m4.json) at 21ad606 completed 144 trials. The [paired run](paired-m4.json) completed 96 more against a debug CLI built before the service changes at 1a145dc. Commands in the archived JSON use repository-relative paths. Both used a shared Cargo target cache.

For sequential 2-byte responses, the paired median moved from 6,516 to 6,511 requests/s. Server CPU moved from 55.02 to 55.18 ms per trial. Sequential 128 KiB forwarding moved from 4,546 to 4,573 requests/s. These results show no clear tiny-response gain. In the separate three-server comparison Kyna’s health request took 106 ms with a 100 ms upstream hold. Neither the second response nor the health request completed before release. The host still serializes callbacks.
