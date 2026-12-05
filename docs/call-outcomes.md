# Synchronous calls and typed outcomes

Decision for [issue #19](https://github.com/qentrah/Kyna/issues/19). The contract below guides new APIs. The examples run with the current CLI and use current syntax.

## Calls and concurrency

An ordinary call runs to completion before returning its value or failure. A request starts at the call site, even if its return value is never read. Two ordinary requests in sequence complete in order. Current `await` passes a synchronous value through.

To overlap two requests, a future concurrency API should let the caller explicitly start each request, keep both task handles, and then join each handle. The requests can progress independently before either join. Joining a task waits for its typed outcome. Tasks belong to a scope that joins them or explicitly cancels and observes their completion, including when the scope propagates an error. This decision reserves the task API and join syntax for a separate proposal.

## Handling a typed outcome

A fallible operation in a new API returns one of two cases, a success containing a value or a failure containing a typed error. A successful lookup may contain a nullable value. A lookup that treats HTTP 404 as absence can return success containing null, while a timeout returns failure with a transport error. Each error exposes a stable kind, the operation that produced it, and relevant structured details. A human-readable message can supplement those fields. [Author’s recommendation on nullable values and outcomes](https://github.com/qentrah/Kyna/issues/19#issuecomment-7371669610)

- To use the value, narrow the outcome to its success case. Access such as `outcome.name` should be rejected. A value carried as `any` still needs an explicit check at runtime before its success payload can be used.
- To pass a failure to the caller, return the outcome or explicitly select propagation from a function with a compatible failure type. Propagation returns early on failure, preserves its kind and origin, and skips dependent work. The operation that turns the outcome into a user-facing diagnostic chooses how to report it. The syntax for narrowing and propagation remains open.
- A typed outcome must be handled, returned, or passed to a consumer of outcomes. Make a bare discarded outcome or an unused outcome binding a compile-time error when its type is known. A caller who intentionally ignores the outcome must use an explicit discard operation.

## Offline CLI examples

Run from the repository root with Python 3 and a built `ky`. Replace `$(command -v ky)` with the path to your CLI if needed. The native build uses dependencies already cached by Cargo. Requests go to a fixture on `127.0.0.1` with an ephemeral port. The timeout endpoint keeps the connection open without sending a response until the client deadline expires.

```sh
python3 tests/tooling/verify_network_examples.py "$(command -v ky)" examples/network --outcomes-only
```

The verifier builds [call_outcomes.kyna](../examples/network/call_outcomes.kyna) through `ky build`, runs each case, and checks its output and exit status. The checked example uses an ordinary object to model an outcome. It checks transport first, applies the lookup's status policy, then parses the JSON on the success path.

| Fixture | Checked lookup, exit 0 | Unchecked `fetch(...).json().name` |
| --- | --- | --- |
| 200 with `{"name":"Ada"}` | `Ada` | `Ada`, exit 0 |
| 404 with `{"message":"Not found"}` | `user absent` | `KRT2002` for missing `name`, exit 1 |
| Timeout | `transport KNET2001` | `KNET2001` at the request, exit 1 |
| 200 with malformed JSON | `decode K5100` | `K5100` at JSON parsing, exit 1 |

The 404 fixture produces a missing-member error when the status check is skipped. A 404 body that includes a `name` could appear to succeed. A bare `http.tryFetch(...)` call followed by `print("continued")` exits 0 for both 404 and timeout. The example verifies both discarded cases. This behavior motivates a dedicated outcome type with a diagnosed discard.

## Compatibility and follow-up contracts

`fetch` and `http.fetch` return the full response for completed transfers, including 4xx and 5xx, and raise on request failure. `httpGet` and `http.get` return the body as text and inherit the same request failure behavior. `http.tryFetch` and `fetchResult` return `{ ok, response, error }`, where `ok` means 2xx and a completed 404 has a response and a null error. `response.json()` and `jsonParse` raise `K5100` for malformed JSON. `parseIP` returns a canonical IPv4 string or null for invalid input. A new outcome-based IP parser should return a distinguishable invalid-address error so a caller can tell an IP conversion failure from a failed request or JSON decode.

[Issue #37](https://github.com/qentrah/Kyna/issues/37) introduces
[`http.request`](networking.md) with an object outcome. Its success case
contains a response on any completed transfer, including 404. Its failure
case carries the operation, a stable kind and code, and a message. A timeout
has a distinct kind. The application can inspect the status and turn it
into successful absence or a status error. The networking guide records the
[diagnostics and alias lifecycle](networking.md#migrating-existing-http-clients).

For [issue #40](https://github.com/qentrah/Kyna/issues/40), [`json.decode`](networking.md#decoding-a-json-body-against-a-shape) returns its own outcome. A successful request with status 200 can still be followed by a decode failure. The decode error retains its kind and operation, with a parse location for malformed JSON or a path and expected and actual types for a shape mismatch. Return the error object intact when adding lookup context or propagating it.
