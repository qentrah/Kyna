# HTTP and API programming

Use `use std::http;` to call `http.request(url, options?)` for HTTP and
HTTPS. A request runs synchronously. A completed transfer returns
`{ ok: true, value: response, error: null }` for any HTTP status, including
404 and 500. A request failure returns
`{ ok: false, value: null, error: failure }`.

On each runtime thread, `http.request` and `fetch` reuse idle connections to
the same upstream when the server allows it. Each call has its own timeout
and headers. The client does not carry cookies from one call to the next.
See the [loopback verification](../tools/benchmark/http_compare/README.md).

## GET

```kyna
use std::http;

const result = http.request("https://api.example.com/v1/items");
if (result.ok) {
    const response = result.value;
    print(response.status, response.headers["content-type"], response.text());
} else {
    print(result.error.kind, result.error.code, result.error.message);
}
```

## JSON POST

```kyna
use std::http;
use std::json;

const result = http.request("https://api.example.com/v1/items", {
    method: "POST",
    body: json.stringify({ name: "Kyna" }),
    timeout: 10000,
    headers: {
        "Content-Type": "application/json",
        Accept: "application/json"
    }
});
if (result.ok) {
    const response = result.value;
    print(response.status);
    if (response.ok) {
        print(response.json());
    } else {
        print(response.text());
    }
} else {
    print(result.error.kind, result.error.code, result.error.message);
}
```

Responses expose `ok`, `status`, `url`, `method`, `headers`, `text()`,
and `json()`. Check the outcome's `ok` to see whether a response arrived.
Check `response.ok` for a 2xx status or apply your own status policy.
Header names in the response are lowercase. Check key presence before indexing
an optional header. `text()` returns the body as a string. `json()` parses
the body and can raise `K5100` for malformed JSON. Use
[`json.decode`](#decoding-a-json-body-against-a-shape) for a separate structured
decode outcome.

- `method` defaults to `GET` and is normalized to uppercase.
- `body` is a string. When it is present and no content type is supplied, Kyna sends `application/json`.
- `timeout` is a positive integer in milliseconds and defaults to 30000.
- `headers` is an object with string values. Quote keys such as `Content-Type` and `X-API-Key`.

## Authentication and cookies

Load secrets from an injected environment or another secure host capability.
Pass credentials in the `headers` option, such as
`{ Authorization: "Bearer " + token }`. Cookie and CSRF values can be
passed as `Cookie` and `"X-CSRF-Token"` headers. Keep credentials out of
source files, diagnostics, logs, crash bundles, and test snapshots.

```kyna
use std::http;

const result = http.request("https://api.example.com/v1/session", {
    headers: {
        "X-API-Key": processEnv("KYNA_API_KEY"),
        Cookie: "session=" + processEnv("KYNA_SESSION"),
        "X-CSRF-Token": processEnv("KYNA_CSRF_TOKEN")
    }
});
if (result.ok) {
    print(result.value.status);
} else {
    print(result.error.kind, result.error.code);
}
```

## Request failures and diagnostics

The failure object has `operation: "http.request"`, `kind`, `code`, and
`message`. Return the object intact when a caller needs to handle the failure.
Branch on `kind` or `code` and use `message` for display.

| Kind | Meaning |
| --- | --- |
| `invalid_request` | Request validation failed. Examples include a nonpositive timeout (`KNET1002`), invalid headers (`KNET1003`), an unsupported URL scheme or malformed HTTP request (`KNET2001`), and request options that cannot be converted to service data (`K5101`). |
| `timeout` | The request exceeded a transport deadline (`KNET2001`). |
| `transport` | The transfer failed, for example during DNS resolution, connection, TLS, or body receipt (`KNET2001`). |

The URL must be a string and the optional second argument must be an object.
The compiler reports `KSEM1204` for wrong arity and `KSEM1205` for incorrect
static argument types, with the source span on the member name. Dynamic
arguments use the normal runtime type checks. A missing bundled import
produces `KSEM2404` on `request`. Use `use std::http as client;` and
`client.request(...)` if the file already has a binding named `http`.

The outcome is an ordinary object, like the current JSON decode outcome.
Check its tag before reading either payload. The language-level typed
outcome, propagation, and diagnosed discard rules are tracked in the
[call outcomes decision](call-outcomes.md).

## Moving from injected HTTP to an explicit import

A source file can construct a reply with the injected `http` namespace.

```kyna
export fn health(request: any): any {
    return http.json({ status: "ok" }, 200);
}
```

To bind the [bundled HTTP library](./stdlib.md#bundled-libraries) explicitly,
add `use std::http;` at the top of that file.

```kyna
use std::http;

export fn health(request: any): any {
    return http.json({ status: "ok" }, 200);
}
```

Both forms use the existing JSON reply operation with status 200. In a
backend project, a separate file that calls `http.server()` adds its own
`use std::http;` when migrating. Routes and the project's `[server]` settings
apply as before. The same import exposes `http.request` in client files.
Existing files can continue using injected `http` and the global HTTP helpers.

## Missing and null JSON fields

`jsonParse(text)` and `response.json()` return dynamic Kyna values. An omitted
key stays absent, while an explicit JSON `null` becomes a stored Kyna `null`.
Reading an absent member directly raises `KRT2002`. After checking
`typeOf(payload) == "object"`, use `keys(payload).contains("name")` before
reading `payload.name`. Membership checks work without a separate
`try`/`catch` for each field. JSON has no `undefined` literal, and an
undeclared identifier in Kyna is a name error.

In a patch request, an omitted `name` can leave the existing name alone,
while `"name": null` can clear it.

The [offline example](../examples/network/json_field_presence.kyna) applies
the same expected shape, `intf NamePatch { name?: str?; }`, to each input.
Run it with `ky run examples/network/json_field_presence.kyna`.

| JSON input | Has key `name` | CLI output |
| --- | --- | --- |
| `{}` | No | `name omitted` |
| `{"name":null}` | Yes | `name is null` |
| `{"name":"Ada"}` | Yes | `name is Ada` |
| `{"name":7}` | Yes | `name must be a string or null` |

Membership answers whether a key exists. To validate the example's shape,
also check for `null` or use `typeOf(name) == "str"` for a string.
The compiler checks field requirements when assigning known object literals to
an interface. Assigning a dynamic parsed value to an interface checks only
that the value is an object. Use `json.decode` to check an entire JSON body
against a declared shape.

### Contract for typed decoding

The `?` after a field name controls presence. The `?` after the type controls
whether a present value may be null.

| Interface field | Key omitted | Key set to null | Key set to a string |
| --- | --- | --- | --- |
| `name: str` | Reject | Reject | Accept |
| `name: str?` | Reject | Accept | Accept |
| `name?: str` | Accept | Reject | Accept |
| `name?: str?` | Accept | Accept | Accept |

Every form rejects a present value of the wrong type, such as an integer.
The decoder keeps accepted omissions absent so callers can still check
membership.

## Decoding a JSON body against a shape

`use std::json;` provides `json.decode(text, shape)`, also available as
`jsonDecode(text, shape)`. Declare the shape with ordinary objects.

```kyna
use std::json;

const shape = {
    "type": "object",
    fields: {
        users: {
            "type": "array",
            items: {
                "type": "object",
                fields: { name: { "type": "str" } }
            }
        }
    }
};
const decoded = json.decode("{\"users\":[{\"name\":7}]}", shape);
if (decoded.ok) {
    print(decoded.value.users[0].name);
} else {
    const error = decoded.error;
    if (error.kind == "type_mismatch") {
        print(error.path, error.expected, error.actual);
    }
}
```

Shapes support `object` with a `fields` map, `array` with an `items`
shape, and the scalar types `str`, `bool`, `int` and `float`. The
numeric types match the values produced by `jsonParse`. Set `optional: true`
on a field to allow omission and `nullable: true` on any shape to allow
explicit null. Both flags default to false. Extra payload keys are kept.

String fields accept inclusive `minLength` and `maxLength` bounds in Unicode code points. For example, `{ "type": "str", minLength: 1, maxLength: 100 }` accepts a name up to 100 code points long. A combining accent counts separately from its base letter. Bounds must be nonnegative integers and the minimum cannot exceed the maximum. A length failure reports `kind: "string_length"`, the field path, actual length, and both bounds (an omitted bound is null).

Keep reusable runtime descriptors in `src/schemas/`. The backend starter exports `userSchema` and `decodeUser(body)` from `src/schemas/user.ky`. Use an interface for checked Kyna code and call the decoder when external JSON enters the application.

Check `ok` before reading the dynamic `value` or the structured `error`.
Each error has `operation: "json.decode"` and a stable `kind`. The decoder
reports the first failure, visiting object fields in key order and array
elements in index order.

| Kind | Error fields |
| --- | --- |
| `malformed_json` | `line`, `column` and `message` from the JSON parser. Locations start at 1. The parser can report column 0 at end of input. |
| `type_mismatch` | `path`, `expected` and `actual`. For example, `$` with `object` and `array`, or `users[0].name` with `str` and `int`. |
| `missing_field` | `path`, `expected` and `actual: "missing"`. |
| `null_not_allowed` | `path`, `expected` and `actual: "null"`. |
| `invalid_shape` | `path` and `message` describing a problem with the descriptor. |

Array indices start at zero. Keys outside ASCII identifier syntax use quoted
bracket notation, for example `users[0]["display.name"]`.

Run `ky run examples/network/json_decode.kyna` for local body fixtures.
The [network verifier](../tests/tooling/verify_network_examples.py) also runs
the example against a loopback HTTP server. The example checks the request
outcome and response status before calling `json.decode(response.text(), shape)`.
A 200 response can produce a separate decode failure with its details intact.

### Future language syntax

A future general-purpose decoder could derive the shape from an interface
declaration such as `intf User { name: str; }`. The syntax for supplying
that type and narrowing or propagating a typed outcome remains open. The
runnable API above takes a runtime descriptor and returns an ordinary object.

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

## Migrating existing HTTP clients

[Issue #37](https://github.com/qentrah/Kyna/issues/37) makes `http.request`
the recommended client operation. The compatibility spellings retain their
current semantics.

| Existing spelling | Current behavior and callers | Migration |
| --- | --- | --- |
| `fetch`, `http.fetch` | Returns a response on any completed transfer and throws on validation or transport failure. Global callers include the weather and fake API store demos, the network auth and cookie, query, status, POST, checkpoint and error examples, the await lesson, and native diagnostic fixtures. `http.fetch` is also in the bundled and injected catalogs and editor completion. | Check `result.ok`, then use `result.value` as the response. Route `result.error` through the caller's existing failure handling. Keep separate handling for JSON parse errors. |
| `fetchResult`, `http.tryFetch` | Returns `{ ok, response, error }`, where `ok` means 2xx and an HTTP error status still has a response and a null error. The call outcomes examples, safe-fetch fixture, and recorded native reference cases retain these spellings. The editor completes both spellings and their result members. | Check `result.ok` for a completed transfer, then use `result.value.ok` wherever the old check required 2xx. Read `result.value` in place of `result.response`. |
| `httpGet`, `http.get` | Returns just the body string for any completed transfer and throws on request failure. Callers include the raw GET demo, native reference cases, and the bundled import CLI and SDK tests. | Call `http.request(url)`, handle failures, then read `result.value.text()`. Keep the old behavior of returning error-status bodies if the caller relies on it. |

The [native reference cases](../tests/rust_native/reference_cases.json) and
[network verifier](../tests/tooling/verify_network_examples.py) also preserve
legacy behavior as coverage. The VS Code catalog, result completions, and
`tryfetch` snippet are migration points for editor tooling. This inventory
covers tracked repository callers. Downstream use must be checked separately
before removal. The [safe request lesson](../examples/learning/05_errors_and_network/safe_fetch.kyna)
and the [JSON decode example](../examples/network/json_decode.kyna) show
migrated `http.tryFetch` callers.

1. Ship the explicit operation and teach it for new code. Migrate callers
   as they are updated, keeping compatibility fixtures. Existing aliases
   continue to compile without a diagnostic in this stage.
2. Once the compiler can emit non-fatal diagnostics in both CLI and SDK,
   deprecate the global `fetch` first. Follow with `http.fetch`,
   `fetchResult`, `http.tryFetch`, `httpGet`, and `http.get` as their
   remaining maintained callers migrate. Warn only when a call resolves to
   the legacy builtin, with the span on the callee or namespace member.
   Suggested message is
   “`fetch` is deprecated. Import `std::http` and call `http.request`.
   Check the outcome before reading `value`.” Tailor the hint to mention
   `value.ok` for the safe aliases and `value.text()` for the body-only
   aliases. A rename-only fix would change control flow and result shape.
3. Remove each alias only in an announced breaking release after at least
   one stable release with its warning, once the maintained examples,
   templates, and tooling use the new operation and tracked downstream
   consumers have migrated. Keep native and REPL coverage for the new
   operation and confirm that callers can preserve their status, body, and
   failure behavior. Retain an actionable diagnostic for the removed
   builtin spelling on unresolved calls. Calls to project-defined
   functions or methods with the same name keep ordinary name resolution.

## Offline request verification

The [request example](../examples/network/http_request.kyna) performs a
loopback GET and JSON POST, inspects 200, 201, 404, and 503 responses, and
handles validation, timeout, and an interrupted transfer. The verifier checks
request headers and the body on the server and runs the same source through
a `ky build` executable and through `ky repl --no-interactive`.

```sh
python3 tests/tooling/verify_network_examples.py "$(command -v ky)" examples/network
```

Ordinary calls already wait for completion. The [call outcomes decision](call-outcomes.md)
describes the current synchronous `await` behavior and follow-up concurrency work.

### Incoming bearer credentials

HTTP route handlers can read `request.bearerToken`. It contains the token from an Authorization header using the Bearer scheme, or `null` when absent or malformed. The backend starter checks it against `KYNA_API_TOKEN` before serving `GET /users/:id`.

### Public files and repeated response headers

```kyna
const app = http.server();
fn cookies(req: any): any {
    return http.response("ok", {headers: {"Set-Cookie": ["sid=one; HttpOnly", "theme=night; SameSite=Lax"]}});
}
app.get("/cookies", cookies);
app.mount("/assets", "public");
app.listen();
```

The native Rust host snapshots the directory at registration. Only mount a trusted public directory. Keep secrets outside it. Reload the server after edits. The snapshot skips hidden names and symlinks and allows up to 32 MiB, 4,096 entries and 32 directory levels. GET and HEAD look up files in registration order and directory paths try index.html. A missing file falls through to later routes. See [#62](https://github.com/qentrah/Kyna/issues/62).

A text header still emits one field. Arrays of strings emit separate fields in order, including cookie attributes ([#63](https://github.com/qentrah/Kyna/issues/63)).

### Reusing a JSON validator

For repeated bodies, create `const validator = json.prepare(shape);` once and call `validator.decode(text)`. The host snapshots the descriptor during preparation. Later edits to it have no effect on the validator. Each decode returns the same structured outcome as `json.decode(text, shape)`, including invalid shapes and malformed input. Use the one-shot version for changing descriptors. Both APIs run in native programs and interactive sessions. The return value is still dynamic.

See [#70](https://github.com/qentrah/Kyna/issues/70) and the [timing and allocation benchmark](../tools/benchmark/json_validator/README.md).

## Incremental request bodies

Use `http.server({streamBody:true})` when a handler must consume binary data before the sender finishes. The default buffered server keeps `req.body`, `req.text()` and `req.json()`. Streaming mode replaces them with three operations.

- `req.read(n)` returns up to `n` bytes as an integer array. Request 1 through 8,192 bytes. A short read is normal. Only an empty array means end of input.
- `req.readSummary()` consumes the remaining bytes and returns an object with `bytes` and `checksum`. The checksum is the sum of unsigned byte values. After reading the first byte of `[5, 0, 255, 1]`, the summary is `{"bytes":3,"checksum":256}`. At end of input both fields are zero. The Rust host uses an 8 KiB buffer and a tested ARM64 NEON loop where available. This avoids creating a Kyna integer array per chunk. See [#117](https://github.com/qentrah/Kyna/issues/117).
- `req.cancel()` stops reading, closes the connection with HTTP 400 and discards the handler response.

Middleware and the route share one cursor. A saved reader expires when dispatch ends. The host drains remaining input before returning success. A declared or cumulative decoded size above 1 MiB yields 413. Incomplete input and read timeouts yield 400. The 30 second request deadline starts at accept. Validate the complete input before committing side effects because a later chunk can fail. Streaming uses the selected listener’s scheduling policy.

See the [upload handler](../tools/benchmark/uploads/server.ky) and [loopback check](../tools/benchmark/uploads/README.md) for [#78](https://github.com/qentrah/Kyna/issues/78).

## Isolated HTTP workers

For a native server that needs to stay responsive during blocking calls, register routes inside a top-level setup function ([#60](https://github.com/qentrah/Kyna/issues/60)).

```kyna
const app = http.server({port: 8080});
fn setup(router: any): void {
    var visits = 0;
    fn count(req: any): any {
        visits = visits + 1;
        return json.stringify(visits);
    }
    router.get("/count", count);
}
app.listenWorkers(3, setup);
```

Each worker runs setup once in a fresh Kyna session. Keep state inside setup. Workers do not inherit initialized module globals or share counters. Requests can reach any worker. Use external storage for shared data. Registration order and the streaming body cursor are local to each request.

HTTP/1.1 clients can reuse a connection unless they request `Connection: close`. Each connection stays on one worker. Pipelined requests run in order. A worker can park up to 256 idle sockets, including clients that have yet to send a byte. Idle sockets expire after roughly five seconds. A partial request or a blocking handler can still occupy the worker. A full worker continues serving its existing connections and waits for space before taking another socket. See the [capacity test](../tools/benchmark/http_compare/capacity/README.md) and [#119](https://github.com/qentrah/Kyna/issues/119).

The Rust host starts 1 to 32 threads and announces readiness after every setup succeeds. It queues up to one socket per worker, then holds the next accepted socket until space opens. Queue time counts toward the request deadline. Forced process termination can interrupt active requests.

Use `app.listen()` for serial execution or interactive sessions. Invalid counts, previously registered routes and unsupported setup functions raise `KHTTP1109`. Setup errors and empty routers raise `KHTTP1110`.
