# Issue review measurements on Apple M4

The release CLIs came from a working tree with local changes. The revision alone cannot reproduce the binaries. The HTTP reports record executable identities and dirty state. [Commands and measurement boundaries](../../../tools/benchmark/README.md#issue-review-workloads).

## Geometry

The runtime now converts two coordinates directly into a fixed-size Rust array. The previous conversion allocated a vector for every point. The [orientation benchmark](geometry.json) checks a sum of 200,000 across 500,000 calls. These are medians from twelve runs after one initial launch per binary.

| Program | First process | Repeat process | Loop only |
| --- | ---: | ---: | ---: |
| Earlier Kyna | 268.65 ms | 31.01 ms | 28.83 ms |
| Updated Kyna | 219.66 ms | 5.44 ms | 3.22 ms |
| Direct Rust | 291.86 ms | 4.28 ms | 0.60 ms |

The Kyna loop improved by a factor of 8.95 and reached about 155 million calls per second. Rust remained faster. Each first launch is a single observation. The separate interactive test creates a session, checks and runs one orientation call, then drops the session. It took about 0.37 ms per 100 sessions. The geometry experiment preceded the subsequent SQLite and static-file changes.

A [separate integer experiment](rejected-threshold.json) used conditional selection to subtract a threshold. All four loops slowed down. We removed the change. The geometry result cannot be generalized to scalar arithmetic.

## HTTP

In the [outbound test](http.json), 64 requests used one upstream TCP connection versus 64 previously. Across eight timed samples the median fell from 12.93 to 9.34 ms including process startup. Each request after the first checked the absence of the earlier authorization header and server cookie.

The [native server control](proxy.json) verified all 2,400 timed responses. Every forwarding case reused a single upstream connection. A single run per configuration gives a regression check and a starting point for profiling.

| Payload | Clients | Local requests/s | Forwarded requests/s | Forwarded p95 | Server CPU for forwarding |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 B | 1 | 7,080 | 6,621 | 0.18 ms | 19.71 ms |
| 2 B | 4 | 15,283 | 9,105 | 0.50 ms | 19.08 ms |
| 128 KiB | 1 | 9,386 | 4,858 | 0.23 ms | 39.06 ms |
| 128 KiB | 4 | 13,012 | 6,405 | 0.67 ms | 38.14 ms |

The health request took 105.38 ms while the upstream was held for 100 ms. It finished after the hold ended. Application callbacks still execute serially. This test has concurrent clients but no matched Go or Rust server.

## Compilation

The [layout test](layouts.json) used 256 functions and verified an output of 36 and a shared invalid argument. Repeated Kyna checks took 4.25 ms for one source file and 5.64 ms for nine. Rust metadata emission took 40.68 and 41.17 ms. These commands perform different work. Compare layouts within each language.

The legacy CLI smoke run warned about the type-heavy fixture crossing its ratio threshold. That ratio divides a full Kyna build and launch by the launch of a prebuilt Rust binary. The outputs matched. The separate check and execution series are more useful for attribution.
