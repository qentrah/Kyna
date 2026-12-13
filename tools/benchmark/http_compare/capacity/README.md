# Test persistent HTTP client capacity

From the repository root, use Go 1.21 or later and a release Kyna CLI. The Go driver starts a fresh local server for each trial, stops it automatically and writes one JSON object per trial.

```sh
target/release/ky build tools/benchmark/http_compare/capacity/server.ky -o target/capacity-server
go run tools/benchmark/http_compare/capacity/main.go target/capacity-server
```

Expect 14 rows. Look for `Active` equal to `Clients` and zero errors on the 2,048-client health trial. The 2,304-client trial deliberately exceeds the eight workers’ 2,048 combined idle slots. Workers keep serving existing sockets while new connections wait for room. Above capacity, the driver can time out before the server takes a socket. See [overload handling #119](https://github.com/qentrah/Kyna/issues/119).

Before this change, c1e0111 sent `Connection: close` after every response. All warmups in the [control run](baseline.jsonl) succeeded and no connection remained open for a second request.

## How to read the output

The [Kyna fixture](server.ky) registers two handlers on eight workers. The Rust host manages sockets. The [Go driver](main.go) opens one dedicated loopback socket per simulated user. It staggers connection attempts by 200 µs and overlaps warmups with a common 3.5 second deadline. This leaves time to start the paced requests before the five-second idle timeout. The control and historical experimental runs used sequential setup. It verifies status 200 and the exact response bytes with a three-second deadline per exchange. It never replaces a lost connection. The first four trials stagger one health request per second per user over ten seconds. The remaining trials run for four seconds with each client sending its next request immediately after receiving the previous response.

- Ready counts sockets that stayed open after warmup. Active counts clients with a successful timed response.
- Errors counts failures during setup or measurement. Closed counts valid responses requesting connection close.
- Responses and RPS exclude startup and warmup. The rate includes time to drain outstanding requests.
- P95us and P99us are latency percentiles in microseconds for successful measured requests, including client validation. Lower is better.

## Integrated Apple M4 run

The [14 measurements](integrated-m4.jsonl) used the native server built with the release CLI from the runtime changes in 7f0519a on macOS arm64. Its executable SHA-256 was `e444e961c3672408aac281c0f54fd59eb33898a91046383f5df21a8a2156b8f1`. The first warmup trial overlapped local verification work.

With 2,048 clients, the server returned all 20,480 scheduled health responses over ten seconds. At 2,304 attempted clients, 256 failed setup. The other 2,048 clients completed all 20,480 requests. A [separate CLI test](../../../../tests/tooling/verify_http_workers.py) fills one worker, checks an existing connection, then releases a slot and verifies that a waiting request succeeds.

All ten continuous trials completed without client errors. At 1,800 clients, health p95 was 17.2 ms and 64 KiB echo p95 was 267 ms. These short loopback trials measure this server configuration and workload. They do not establish a production user limit.

## Historical experimental run

The [experimental samples](m4.jsonl) came from an unpublished working tree based on 17d7668. Its server used the same routes and response bodies with `http.server({workers: 8})` and `app.listen()`. That build added persistent sockets with 256 idle slots per worker. The executable SHA-256 was `e01d716bb62e519be15c69418015391709b26c0b7e880f9599ce0b52633455aa`. The current fixture uses the supported `listenWorkers` API.

In one ten-second trial 2,048 clients completed 20,480 health checks without errors. At 2,304 attempted clients, 254 failed and two received closing responses during warmup. To isolate the limit with one experimental worker, fill its 256 idle slots and briefly delay the next client's first request. See [overload handling #119](https://github.com/qentrah/Kyna/issues/119).

With continuous requests, 1,800 clients completed health checks and 64 KiB echoes without errors in separate trials. Health p95 was 38 ms and echo p95 was 222 ms. These short local trials omit TLS, authentication, database queries and external services.
