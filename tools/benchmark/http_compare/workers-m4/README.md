# HTTP workers and direct text reads on Apple M4

These loopback runs use Kyna f4f7c46 and the default native build. The paired baseline is the debug CLI from 3c884b7. The two comparisons include 150,600 measured requests over 240 trials. Every body matched and upstream reuse checks passed. Timings depend on this machine, the Python client and the local upstream.

## Blocking and shutdown

With an upstream held for about 100 ms, the [serial listener](serial.json) started 0 of 63 health replies before release. [Three workers](pool.json) started all 63. Both runs used three repetitions each at 1, 4 and 16 pending requests. In the separate two-fetch probe, health took 105.12 ms serially and 0.53 ms with workers. These are single observations. Only the worker version finished the second fetch before the first was released.

The Rust host limits the queue to the worker count, with one more accepted socket waiting when full. A host test checks backpressure and draining when the sender closes. Sending SIGTERM immediately disconnected both probe clients in both modes. Applications that require graceful shutdown still need a draining mechanism. See [#60](https://github.com/qentrah/Kyna/issues/60) and the [worker API](../../../../docs/networking.md#isolated-http-workers).

## Serial before and after

The [direct read fixture](../direct.ky) checks 10,000 mock response bodies per batch. The nested median of [six alternating process pairs](direct.json) fell from 1,285 to 196 ns per read after discarding three warmup batches per process. This measures the cost of reading the text without allocating unused response fields and callbacks. It excludes sockets. Saved responses, custom methods and programs that inspect GC statistics keep the general path.

[Paired loopback trials](paired.json) show a smaller effect. Medians below cover six runs per cell. CPU is server process time per trial in ms, including startup and warmup. The p95 columns are client latency in ms. Each trial measured 1,000 or 999 small requests, or 256 or 255 large requests, depending on client count. Compare CPU within each row.

| Route, bytes, clients | Before req/s | CPU | p95 | After req/s | CPU | p95 |
|---|---:|---:|---:|---:|---:|---:|
| /small 2 1 | 12,061 | 21.36 | 0.102 | 11,914 | 21.25 | 0.102 |
| /small 2 3 | 14,752 | 20.55 | 0.304 | 14,665 | 20.32 | 0.306 |
| /plain 2 1 | 6,447 | 56.82 | 0.189 | 6,425 | 54.52 | 0.187 |
| /plain 2 3 | 9,090 | 56.63 | 0.433 | 9,210 | 53.84 | 0.438 |
| /large 131072 1 | 8,149 | 18.35 | 0.161 | 8,551 | 18.23 | 0.157 |
| /large 131072 3 | 12,458 | 18.75 | 0.410 | 12,695 | 18.18 | 0.412 |
| /plain 131072 1 | 4,425 | 36.19 | 0.303 | 4,576 | 35.68 | 0.260 |
| /plain 131072 3 | 6,013 | 40.24 | 0.714 | 6,308 | 39.39 | 0.663 |

For the tiny sequential proxy, CPU dropped about 4% while throughput was essentially flat. Large three-client proxy throughput rose 4.9%, though the local control also improved 1.9%. The trial cannot attribute the entire change to response conversion. See [#66](https://github.com/qentrah/Kyna/issues/66).

## Three active handlers

The [three-language run](workers.json) rotates through all six orders. Local routes return fixed text. The plain route forwards an upstream body. The same units apply. Kyna led the three-client 128 KiB proxy here, while Rust led the 2-byte proxy and used less CPU on both. Worker overhead can lower throughput for short requests. Use the pool for independent slow handlers.

| Route, bytes, clients | Kyna req/s | CPU | p95 | Rust req/s | CPU | p95 | Go req/s | CPU | p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| /small 2 1 | 10,577 | 26.34 | 0.116 | 10,832 | 22.19 | 0.116 | 10,279 | 45.07 | 0.119 |
| /small 2 3 | 11,791 | 33.89 | 0.346 | 13,900 | 28.98 | 0.317 | 13,207 | 52.17 | 0.350 |
| /plain 2 1 | 6,171 | 59.75 | 0.196 | 7,028 | 33.37 | 0.179 | 6,061 | 86.70 | 0.199 |
| /plain 2 3 | 8,671 | 72.18 | 0.489 | 8,896 | 46.81 | 0.525 | 8,650 | 97.36 | 0.501 |
| /large 131072 1 | 7,972 | 19.39 | 0.160 | 7,055 | 18.00 | 0.180 | 6,379 | 43.91 | 0.220 |
| /large 131072 3 | 11,731 | 23.73 | 0.383 | 9,555 | 21.74 | 0.470 | 9,986 | 47.72 | 0.473 |
| /plain 131072 1 | 4,373 | 37.57 | 0.269 | 4,551 | 28.20 | 0.263 | 3,705 | 80.50 | 0.390 |
| /plain 131072 3 | 7,134 | 46.88 | 0.611 | 6,611 | 34.74 | 0.670 | 5,830 | 104.06 | 0.771 |

## Reproduce

Run from the repository root with a clean checkout and a saved baseline CLI from 3c884b7. The JSON records the compiler and server hashes for the wire runs. Use separate output paths for the two direct binaries.

```sh
b=tools/benchmark/http_compare
cargo build --locked -p ky --bin ky
target/before-ky build "$b/direct.ky" -o target/direct-old
target/debug/ky build "$b/direct.ky" -o target/direct-new
python3 -B "$b/response.py" target/direct-old target/direct-new
python3 -B "$b/scheduling.py" target/debug/ky
python3 -B "$b/scheduling.py" target/debug/ky --workers 3
python3 -B "$b/compare.py" target/debug/ky target/paired.json --baseline target/before-ky
python3 -B "$b/compare.py" target/debug/ky target/workers.json --workers 3
```
