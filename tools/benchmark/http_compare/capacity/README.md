# Test persistent HTTP client capacity

From the repository root, use Go 1.21 or later and a release Kyna CLI. The Go driver starts a fresh local server for each trial, stops it automatically and writes one JSON object per trial.

```sh
target/release/ky build tools/benchmark/http_compare/capacity/server.ky -o target/capacity-server
go run tools/benchmark/http_compare/capacity/main.go target/capacity-server
```

At c1e0111 the server sends `Connection: close` after each response. Expect 14 rows with `Closed` equal to `Clients`, zero errors and no timed requests. This means that every warmup returned the expected result and no connection remained open for a second request. See the [control run](baseline.jsonl). Use a server with persistent HTTP/1.1 connections to measure sustained load.

## How to read the output

The [Kyna fixture](server.ky) registers two handlers on eight workers. The Rust host manages sockets. The [Go driver](main.go) opens one dedicated socket per simulated user sequentially on loopback. It verifies status 200 and the exact response bytes with a three-second deadline per exchange. It never replaces a lost connection. The first four trials stagger one health request per second per user over ten seconds. The remaining trials run for four seconds with each client sending its next request immediately after receiving the previous response.

- Ready counts sockets that stayed open after warmup. Active counts clients with a successful timed response.
- Errors counts failures during setup or measurement. Closed counts valid responses requesting connection close.
- Responses and RPS exclude startup and warmup. The rate includes time to drain outstanding requests.
- P95us and P99us are latency percentiles in microseconds for successful measured requests, including client validation. Lower is better.

## Experimental Apple M4 run

The [experimental samples](m4.jsonl) came from an unpublished working tree based on 17d7668. Its server used the same routes and response bodies with `http.server({workers: 8})` and `app.listen()`. That build added persistent sockets with 256 idle slots per worker. The executable SHA-256 was `e01d716bb62e519be15c69418015391709b26c0b7e880f9599ce0b52633455aa`. The fixture above uses the worker API on main and cannot reproduce that runtime from this PR alone.

In one ten-second trial 2,048 clients completed 20,480 health checks without errors. At 2,304 attempted clients, 254 failed and two received closing responses during warmup. To isolate the limit with one experimental worker, fill its 256 idle slots and briefly delay the next client's first request. See [overload handling #119](https://github.com/qentrah/Kyna/issues/119).

With continuous requests, 1,800 clients completed health checks and 64 KiB echoes without errors in separate trials. Health p95 was 38 ms and echo p95 was 222 ms. These short local trials omit TLS, authentication, database queries and external services.
