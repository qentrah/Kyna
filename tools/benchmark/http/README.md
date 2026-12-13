# Local HTTP comparison on Apple M4

The same Go client calls Kyna, Go net/http and Rust Hyper over HTTP/1.1 on 127.0.0.1. Kyna owns the handlers and routing configuration. Its Rust service library parses HTTP, buffers requests and sends responses. The references use Go’s standard library and Hyper on Tokio. Python starts the servers and rotates their order. [Concurrent comparison request](https://github.com/qentrah/Kyna/issues/67) · [Serial callback limitation](https://github.com/qentrah/Kyna/issues/60)

## HTTP CPU comparison

Kyna uses eight isolated workers in both builds. The baseline matches the previous [persistent](optimized-keep.json) and [fresh](optimized-fresh.json) executable hashes. The Go and Rust binaries also match. The Rust host now uses httparse directly for complete, simple HTTP/1.1 GET and fixed-length POST headers, reads remaining bytes into the final body buffer and encodes plain 200 replies in a stack buffer. Streaming, chunked input and expectations still use ureq-proto. Workers only signal the acceptor when it needs a worker. The Kyna runtime builds request objects at the first matching handler and reuses literal route text.

Across the 320,000 timed requests in the two tables, all response checks passed. All 256,000 persistent requests reused their connections. With eight persistent clients, median CPU per health batch fell **19.3%**, improving in six of eight rounds. Echo CPU fell **14.2%**, improving in every round. Health throughput rose 2.3% while echo throughput fell 0.6%. Kyna still used 45.8% more CPU than Rust for health and 8.9% more for echo. Both used less CPU than Go.

With fresh connections Kyna used less CPU than both references in all four cases. Compared with the previous Kyna build, single-client health CPU rose 6.4% and eight-client echo CPU rose 2.9%. Eight-client echo throughput fell 2.4% and p95 increased 3.4%. The other two fresh workloads used less CPU than before. The measurements cover the combined changes, so they cannot isolate the contribution of any one optimization.

Each cell gives **requests/s · p95 latency in µs · server CPU in ms per batch**. Each number is the median of eight runs. Server CPU includes all server threads, startup and 80 warmups. Compare CPU within a row since batch sizes differ.

### Persistent connections

| Route | Clients | Previous Kyna | Kyna | Go | Rust |
| --- | ---: | ---: | ---: | ---: | ---: |
| Health | 1 | 30,643 · 65 · 34.30 | 31,999 · 64.5 · 29.04 | 28,808 · 60 · 63.58 | 32,479 · 64 · 28.58 |
| Health | 8 | 87,937 · 134.5 · 47.50 | 89,926 · 128 · 38.35 | 86,023 · 138 · 68.57 | 92,219 · 131.5 · 26.30 |
| Echo 64 KiB | 1 | 14,622 · 120 · 65.20 | 15,724 · 115 · 55.70 | 14,396 · 132 · 141.70 | 15,517 · 114 · 72.69 |
| Echo 64 KiB | 8 | 23,680 · 599.5 · 98.92 | 23,535 · 613 · 84.92 | 18,634 · 763 · 287.20 | 23,238 · 629.5 · 78.01 |

[Raw samples and executable hashes, 2,000 timed requests per batch](cpu-keep.json)

### Fresh connections

| Route | Clients | Previous Kyna | Kyna | Go | Rust |
| --- | ---: | ---: | ---: | ---: | ---: |
| Health | 1 | 10,751 · 160 · 20.75 | 10,980 · 170.5 · 22.08 | 10,617 · 163.5 · 42.59 | 11,416 · 163.5 · 24.72 |
| Health | 8 | 19,637 · 544.5 · 30.96 | 19,881 · 534.5 · 26.71 | 19,989 · 534 · 40.98 | 20,483 · 516 · 27.43 |
| Echo 64 KiB | 1 | 7,288 · 226 · 33.13 | 7,819 · 197 · 30.78 | 6,899 · 226.5 · 65.54 | 7,739 · 208 · 40.19 |
| Echo 64 KiB | 8 | 12,731 · 948 · 43.36 | 12,432 · 980.5 · 44.62 | 11,359 · 1060.5 · 119.47 | 12,236 · 1023.5 · 54.70 |

[Raw samples and executable hashes, 500 timed requests per batch](cpu-fresh.json)

### Longer persistent batches

Eight clients ran 10,000 requests per batch to reduce the influence of startup and warmup. All 640,000 timed responses passed validation without new connections. Median Kyna CPU fell 18.4% for health and 21.8% for echo versus the saved build. Throughput was within 0.4% of Rust on both routes. Kyna used 39.7% more CPU than Rust on health and 4.2% more on echo. These runs still include scheduling and loopback overhead. The measurements do not attribute the remaining difference to any single component.

| Route | Clients | Previous Kyna | Kyna | Go | Rust |
| --- | ---: | ---: | ---: | ---: | ---: |
| Health | 8 | 99,085 · 132.5 · 223.93 | 103,075 · 133.5 · 182.67 | 89,214 · 150.5 · 327.56 | 103,440 · 131.5 · 130.79 |
| Echo 64 KiB | 8 | 23,066 · 643.5 · 441.14 | 23,476 · 630.5 · 345.17 | 17,830 · 813.5 · 1,278.99 | 23,465 · 626.5 · 331.30 |

[Long-run samples and executable hashes](cpu-long.json)

### Streaming checksum on ARM64

A separate release-mode test summed the same 8 KiB block 150,000 times per round. It alternated order and checked each total against Rust. The [eight-round medians](checksum-m4.json) were 10.44 ms for ARM64 NEON and 18.17 ms for the Rust loop, a 42.6% reduction in elapsed time. This measures hot data in memory. Neither HTTP route calls the streaming checksum. Run `cargo test --release --locked -p kyna-services compare_checksum_kernels -- --ignored --nocapture` for timings in nanoseconds.

### Previous worker measurements

The prior [persistent](runtime-keep.json) and [fresh](runtime-fresh.json) runs measured Unix readiness registration and buffer reuse. The profiling data below describes that earlier worker queue. [CPU investigation](https://github.com/qentrah/Kyna/issues/118)

A separate instrumented build counted the first 8,000 requests with eight clients. Health checks registered eight sockets and echoes registered nine, including startup connections. The Unix worker made no per-request socket mode changes. Each request created six tracked nodes before the handler ran. Timing probes covered request object construction and route selection, queue entry and withdrawal, and registration. The figures below sum elapsed time across workers, so they include contention and instrumentation overhead. They are separate from the CPU measurements above.

| Workload | Request setup | Worker queue | Socket registration |
| --- | ---: | ---: | ---: |
| Health | 23.15 ms | 10.79 ms | 0.007 ms |
| Echo 64 KiB | 42.83 ms | 5.60 ms | 0.008 ms |

A six-round check held the compiler and runtime adapter fixed and changed the worker loop alone. For 4,000 timed requests per batch with eight persistent clients, median CPU fell from 115.14 to 103.09 ms for health and from 289.85 to 257.04 ms for echo. The final build also polls available body data before setting a blocking read timeout.

### Earlier measurements

The [previous fresh](scheduled-fresh.json) and [persistent](scheduled-keep.json) runs compared a dedicated acceptor with the [original eight-worker implementation](fresh.json). The [first comparison](results.json) measured request body copies and vectored writes. Use the paired results within each experiment because system load varies across sessions.

## Method

Each batch starts a server on a new port, warms it with 80 requests and measures one closed-loop batch. Each client waits for its response before sending another request. GET /health returns two bytes. POST /echo buffers and returns 65,536 ASCII bytes. The client checks status 200 and every byte, aborting on failures. It counts TCP dials separately for the timed interval. The server order rotates each round with 250 ms between batches. Latency includes client work, validation and any connection setup. Throughput and latency exclude compilation, startup and warmup.

Both suites ran on loopback. Batch sizes differ by connection policy to limit accumulation of closed sockets. These figures depend on the client, OS and workload. The echo handler uses the buffered API. A [separate CLI test](../../../tests/tooling/verify_http_workers.py) holds a streaming upload open and checks that another worker can respond.

## Reproduce

Run from the repository root with Go, Rust, Cargo and Python 3. The recorded machine used macOS 27.2.1 arm64, Go 1.26.7, Rust 1.98.1, Hyper 1.13.1 and Tokio 1.54.2.

```sh
cargo build --release --locked -p ky
target/release/ky build tools/benchmark/http/server.ky -o target/kyna-http
go build -o target/go-http tools/benchmark/http/bench.go
cargo build --locked --release --manifest-path tools/benchmark/http/Cargo.toml --target-dir target/http-reference
python3 tools/benchmark/http/compare.py --kyna target/kyna-http --go target/go-http --rust target/http-reference/release/http-reference --output target/http.json
python3 tools/benchmark/http/compare.py --kyna target/kyna-http --go target/go-http --rust target/http-reference/release/http-reference --keep --rounds 8 --count 2000 --output target/keep.json
python3 tools/benchmark/http/compare.py --kyna target/kyna-http --go target/go-http --rust target/http-reference/release/http-reference --keep --rounds 8 --count 10000 --clients 8 --output target/long.json
python3 tests/tooling/verify_http_workers.py target/release/ky
```

For paired comparisons, add `--baseline /path/to/saved-server` to each comparison command with the previous eight-worker binary. The recorded executables came from a working tree with local changes.
