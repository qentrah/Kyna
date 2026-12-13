# HTTP and API programming

Kyna provides `httpGet(url)` for a raw response body and `fetch(url, options?)` for structured HTTP and HTTPS requests. All network operations are fallible and should be protected with `try`/`catch`.

```kyna
try {
    const response = fetch("https://api.example.com/v1/items", {
        method: "POST",
        body: jsonStringify({ name: "Kyna" }),
        timeout: 10000,
        headers: {
            "Content-Type": "application/json",
            Accept: "application/json"
        }
    });
    const result = response.json();
    print(response.status, result);
} catch (failure) {
    print(failure.code, failure.message);
}
```

Request options are:

- `method`: HTTP method string; defaults to `GET` and is normalized to uppercase;
- `body`: request body string, commonly produced by `jsonStringify`;
- `maxResponseBytes` limits the buffered response body in bytes and defaults to 10 MiB. An oversized response raises `KNET2001`.
- `timeout`: positive timeout in milliseconds;
- `headers`: object whose values must be strings. Quoted object keys support names such as `Content-Type`, `X-API-Key`, and `X-CSRF-Token`.

Responses expose `ok`, `status`, `url`, `method`, `headers`, `text()`, and `json()`. `ok` is true for status codes from 200 through 299. HTTP 4xx and 5xx statuses remain inspectable responses; transport failures throw a catchable `Error`.

## Authentication and cookies

Load secrets from an injected environment or another secure host capability. Never commit production credentials in a `.kyna` file.

```kyna
const token = processEnv("KYNA_API_TOKEN");
const response = fetch("https://api.example.com/v1/profile", {
    timeout: 10000,
    headers: { Authorization: "Bearer " + token }
});
```

API keys and cookies are ordinary headers:

```kyna
const response = fetch("https://api.example.com/v1/session", {
    headers: {
        "X-API-Key": processEnv("KYNA_API_KEY"),
        Cookie: "session=" + processEnv("KYNA_SESSION"),
        "X-CSRF-Token": processEnv("KYNA_CSRF_TOKEN")
    }
});
```

Authorization and cookie values must be redacted from diagnostics, logs, crash bundles, and test snapshots. Query values are removed from network failure endpoints.

## Failure model

- `KNET1001`: invalid `fetch` arguments;
- `KNET1002`: invalid method/body/timeout option;
- `KNET1003`: invalid header container or non-string header value;
- `KNET2001`: DNS, connection, TLS, send, receive, timeout, HTTP-transfer, or other transport failure;
- `KNET2100`: response-only operation used with a non-response value;
- `K5100`: response or input JSON is malformed.

Caught errors expose `code`, `message`, and `cause`. Uncaught errors additionally produce a source excerpt and runtime call frames.

## Examples and deterministic tests

The [`examples/network/`](../examples/network/) directory contains standalone programs for:

- deterministic request/response checkpoints;
- raw response text and JSON decoding;
- POST bodies and content-type headers;
- Bearer authorization and API-key headers;
- cookies and CSRF headers;
- query parameters;
- HTTP status handling;
- caught transport failures;
- public no-key API smoke tests.

Ordinary CI never requires a public service. The runtime test suite injects a recording network adapter and verifies method, body, timeout, authorization, API-key, cookie, and content-type transport. It also checks 401 responses, invalid response JSON, TLS failures, and timeouts. Public API examples are compiled in CI and can be run separately as opt-in smoke tests.

## Non-throwing requests

Use `http.tryFetch(url, options)` or its global alias `fetchResult(url, options)` when request failure is expected application state and an outer `try`/`catch` would add noise. It always returns an object with:

- `ok`: whether the request completed with a 2xx HTTP status;
- `response`: the normal response object when transport completed, otherwise `null`;
- `error`: a typed Kyna `Error` for validation, DNS, TLS, connection, or timeout failure, otherwise `null`.

HTTP responses such as 401 and 500 remain available in `response`; they do not become transport errors. Use ordinary `fetch` when the caller should catch or propagate failures. See `examples/network/fetch_result.kyna` for both paths.

## Awaiting a network result

`await expr` is a unary prefix operator that binds the result of a call before the program continues. It reads naturally around network processing such as `fetch(...).json()`, where the response must arrive and be decoded before the value is bound:

```kyna
try {
    const users = await fetch("https://api.example.com/v1/users").json();
    print(len(users), users[0].name);
} catch (failure) {
    print(failure.code, failure.message);
}
```

`await` currently passes synchronous results through, so `await fetch(...)` code compiles as native code. An event loop is tracked separately in `docs/implementation-status.md`. See `examples/language/await_and_network.kyna` for a deterministic `await` computation and `await fetch(...).json()` pair.

## Connection reuse and response fields

The native client shares a connection pool for the lifetime of a runtime thread. The request builder, headers, limits and timeouts are per call. There is no automatic cookie jar. Repeated response fields from a Kyna server can use an array of strings. Incoming client response headers exposed by `fetch` remain a single-value map.

```kyna
return http.response("ok", {headers: {
    "Set-Cookie": ["sid=one; Path=/; HttpOnly", "theme=night; SameSite=Lax"]
}});
```

## Public directory mounts

Register `app.mount("/assets", "public");` before `app.listen();`. Earlier middleware still runs. GET and HEAD look up the exact file or a directory's index.html. Missing files continue to the next route. The directory is relative to the server working directory. Use a dedicated, trusted public directory and keep it stable during startup.

The host snapshots files once at registration, ignoring dotfiles and symbolic links. Restart to publish changes. Mounts are limited to 32 MiB each, 4,096 directory entries and 32 nested directories. Requests never supply filesystem paths. Binary data is preserved, common web extensions receive a content type, and unrecognized extensions use application/octet-stream. A failed registration reports KHTTP1105.

## HTTP server workers and streaming

```kyna
include http;

const app = http.server({workers: 4});

fn countBytes(req: any): any {
    var total = 0;
    var chunk = req.readChunk();
    while (len(chunk) > 0) {
        total = total + len(chunk);
        chunk = req.readChunk();
    }
    return http.json({bytes: total});
}

app.postStream("/count", countBytes);
app.listen();
```

The default is one worker. Native programs accept 1–64 workers. Each worker runs the module from the beginning and owns its globals, closures, middleware and routes. Keep startup actions safe to repeat. Use a database for state shared across workers. The interactive evaluator supports one worker. Invalid worker counts and requests for multiple interactive workers raise KHTTP1106.

One Rust thread accepts connections and scans workers in round-robin order, assigning each connection to the next available worker. Workers without open connections sleep until assigned a socket. Workers with idle connections poll for both incoming requests and new assignments. When all workers are busy, the acceptor holds one socket and leaves further connections in the operating system backlog. Each worker processes one active request at a time and polls up to 256 idle connections, including clients that have yet to send their first byte. Connection reuse is automatic unless the client asks to close or the worker reaches its idle limit. Idle sockets expire after about five seconds. A blocked handler occupies its worker. Requests on the same connection run in order.

For `postStream`, the handler can start before the entire upload arrives. Each `req.readChunk()` returns up to 8,192 integer bytes and an empty array signals the end. Read boundaries can differ from wire chunks. The buffered body is empty on streaming routes. Middleware sees the same reader, so bytes consumed there are unavailable to the handler. The server drains unread bytes before replying and invalidates retained readers when the handler returns.

When you only need the byte count and a simple checksum, replace the body of `countBytes` with `return http.json(req.readSummary());`. The Rust host consumes the remaining bytes with a reusable 8 KiB buffer. Kyna receives an object with two integers. `bytes` counts the bytes consumed by this call and `checksum` sums their unsigned values. For example, bytes 0, 255 and 1 produce `{"bytes":3,"checksum":256}`. After either reader reaches the end, `readSummary()` returns zero for both fields and `readChunk()` returns an empty array.

On ARM64 targets with NEON, the Rust host uses a small assembly loop for complete 64-byte groups. Rust handles the remaining bytes and provides the full implementation on other targets. A [differential test](../crates/kyna-services/src/server/checksum.rs) compares it with a Rust byte sum across offsets, partial groups and 8 KiB boundaries. This optimization applies only to `readSummary()`.

The [allocation test](../crates/kyna-runtime/tests/http_upload.rs) compares both readers on the same 1 MiB binary upload and verifies the checksum, end of stream, disconnects and size limit. It records cumulative Rust heap allocation and peak live heap growth during each handler’s read, excluding the client and stack buffers. Run `cargo test --locked -p kyna-runtime --features interactive --test http_upload -- --nocapture`. [Issue #117](https://github.com/qentrah/Kyna/issues/117)

The total request limit is 1 MiB and the read deadline is 30 seconds. Invalid or interrupted streams raise KHTTP2002 during reads. The host closes the connection on malformed input or timeout (400) and oversized uploads (413). Ordinary POST handlers still receive `req.body`, `req.text()` and `req.json()`.

The [native CLI test](../tests/tooling/verify_http_workers.py) checks independent request progress, binary chunks, buffered requests and connection reuse. See [worker scheduling](https://github.com/qentrah/Kyna/issues/60), [incremental reads](https://github.com/qentrah/Kyna/issues/78) and [matched HTTP benchmarks](../tools/benchmark/http/README.md).
