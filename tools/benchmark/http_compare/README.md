# Comparing buffered HTTP proxies

From the repository root, build the local CLI and run the comparison on Unix with Python 3, Go and Rust installed.

```sh
cargo build --locked -p ky
python3 tools/benchmark/http_compare/compare.py target/debug/ky /tmp/http-results.json
```

The runner builds a native Kyna program, a Rust tiny_http/ureq proxy and a Go net/http proxy. All three fetch the same ASCII response into memory before returning it. A Python client opens a fresh downstream connection for every request. Each server warms up with twenty requests. The runner checks the status, full response body and continued reuse of the upstream TCP connection. Each payload runs in all six permutations of server order. Builds finish before timing begins.

The JSON preserves individual runs. Throughput includes the client, server and loopback upstream. The p95 is the nearest-rank percentile of end-to-end request times within a run. Process CPU is user plus system time for the server child from launch through exit, including warmup. Compare CPU within the same workload. The Rust reference handles one request at a time, matching the sequential client. These results only describe the buffered forwarding path and do not measure concurrent scheduling.

The Go reference explicitly sets Content-Length after buffering so that large replies use fixed-length framing, matching the Kyna and Rust responses. The comparison excludes the middleware, authentication, gated scheduling and saturation probes in the separate Kyna HTTP suite.

Render a visual summary with `python3 tools/benchmark/http_compare/chart.py /tmp/http-results.json /tmp/http-results.html`. Bar lengths are normalized separately within each workload and metric.

See the [measured results and comparison chart](REPORT.md). The recorded run used an experimental client. Kyna now pools connections per runtime thread using the existing Rust HTTP library. Request headers and timeouts remain local to each call. The Cargo build cache contains generated service source, so keep it private to the build user.

To reproduce the [connection reuse check](https://github.com/qentrah/Kyna/issues/61), run `python3 tests/tooling/verify_http_pool.py target/debug/ky`. Pass `--baseline /path/to/previous/ky --output /tmp/pool.json` for alternating measurements. The test verifies edited service rebuilds, checks that credentials and cookies stay isolated, and counts upstream TCP connections for 64 requests per process.
