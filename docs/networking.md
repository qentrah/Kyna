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
apply as before. The same import makes `http.fetch` and `http.tryFetch`
explicit in client code, with the same request options and response objects.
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

## Non-throwing requests

Use `http.tryFetch(url, options)` or its global alias `fetchResult(url, options)` when request failure is expected application state and an outer `try`/`catch` would add noise. It always returns an object with:

- `ok`: whether the request completed with a 2xx HTTP status;
- `response`: the normal response object when transport completed, otherwise `null`;
- `error`: a typed Kyna `Error` for validation, DNS, TLS, connection, or timeout failure, otherwise `null`.

HTTP responses such as 401 and 500 remain available in `response`, with `error` set to `null`. Use ordinary `fetch` when the caller should catch or propagate failures. The [safe fetch lesson](../examples/learning/05_errors_and_network/safe_fetch.kyna) shows how to report transport errors and HTTP statuses, and how to decode a successful JSON response. Set `KYNA_LEARNING_FETCH_URL` to try the lesson with your own endpoint.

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

The [call outcomes decision](call-outcomes.md) specifies synchronous defaults and failure handling for new APIs and provides a runnable offline user-lookup example.
