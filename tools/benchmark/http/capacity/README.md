# Persistent client capacity on Apple M4

Run from the repository root with Go 1.21+ and the release Kyna CLI.

```sh
target/release/ky build tools/benchmark/http/server.ky -o target/kyna-http
go run tools/benchmark/http/capacity/main.go target/kyna-http
```

The [recorded run](m4.jsonl) used the Kyna binary from the [CPU comparison](../cpu-long.json). Kyna defines the routes and eight workers. The Rust host owns the sockets and parks up to 256 idle connections per worker. The Go client runs on the same host, opens one socket per user sequentially and checks a warmup response on each. It validates every status and response body with a three-second deadline. No socket is replaced. This dedicated-socket test uses a different client than the pooled Go HTTP comparison.

Each row is one short trial on a new server. Ready counts persistent connections after warmup. Active counts clients with a successful measured request. Errors count failures during setup or measurement. Closed counts valid replies requesting connection close. P95us and P99us are response times in microseconds for successful measured requests, excluding connection setup. Continuous clients wait for each reply before sending the next request. The paced test staggers requests across each second.

At one health check per second for ten seconds, 2,048 clients completed all 20,480 requests. At 2,304 attempted clients, 254 failed and two received a closing response during warmup. To reproduce with one worker, fill its 256 idle slots, then connect one more client and briefly delay its first request. See [overload handling #119](https://github.com/qentrah/Kyna/issues/119).

With continuous requests for four seconds, 1,800 clients completed health checks and 64 KiB echoes without errors in separate trials. Health p95 was 38 ms and echo p95 was 222 ms. At an illustrative 100 ms p95 target, the largest passing echo trial had 1,024 clients. These are short loopback measurements without TLS, authentication, database queries or external services.
