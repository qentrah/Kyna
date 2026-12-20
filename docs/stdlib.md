# Standard library

## Bundled libraries

Use a `std::` path to bring a library that ships with Kyna into scope.

```kyna
use std::io;

io.write("message.txt", "Hello, Kyna");
print(io.read("message.txt"));
```

Existing code can also call `fs.write` and `fs.read`. The
[file-edit example](../examples/standard_library/environment_and_file_edit.kyna)
also exercises JSON I/O and directory operations through `fs`.

`use std::<name>;` binds a bundled namespace to its final path component in the
importing file. Place it with the file's imports, before other top-level
declarations. `use std::<name> as <alias>;` binds the namespace under an explicit
name. The compiler resolves `std::` paths against the catalog below, independent
of the filesystem, module search paths, and project dependencies. Bundled
namespaces are available without installation and have no module initializer.

### Namespace catalog

The middle column names the existing compiler operations, using their
current source spellings. The runtime column gives the corresponding dispatch
targets in the same order. A slash separates targets selected by argument
count, from fewest to most. Explicit namespace imports preserve each
operation's current signatures, overloads, results, errors and host capabilities.

| Bundled path | Member → existing operation | Runtime dispatch |
| --- | --- | --- |
| `std::io` | `read` → `readFile`, `write` → `writeFile`, `readJson` → `readJsonFile`, `writeJson` → `writeJsonFile`, `copy` → `copyFile`, `createDirectory` → `createDirectory`, `exists` → `fileExists`, `remove` → `removePath`, `list` → `listDirectory` | `read_file`, `write_file`, `service_read_json`, `service_write_json`, `copy_file`, `create_directory`, `file_exists`, `remove_path`, `list_directory` |
| `std::http` | `request` → `http.request`, `get` → `httpGet`, `fetch` → `fetch`, `tryFetch` → `fetchResult`, `server` → `httpServer`, `response` → `httpResponse`, `json` → `httpJson`, `redirect` → `httpRedirect` | `service_request_url` / `service_request`, `service_http_get`, `service_fetch_url` / `service_fetch`, `service_try_url` / `service_try_fetch`, `service_server` / `service_server_options`, `service_reply` / `service_reply_options`, `service_reply_json` / `service_reply_json_status`, `service_redirect` / `service_redirect_status` |
| `std::collections` | `sort` → `sort`, `unique` → `unique` | `sorted` / `sort_with`, `unique` |
| `std::console` | `log` → `log` | `log` |
| `std::crypto` | `sha256` → `cryptoSha256` | `service_sha256` |
| `std::db` | `query`, `execute` → `dbQuery` | `service_db` / `service_db_params` for both |
| `std::gui` | `window` → `guiWindow`, `row` → `guiRow`, `column` → `guiColumn`, `text` → `guiText`, `input` → `guiInput`, `read` → `guiRead`, `button` → `guiButton`, `after` → `guiAfter`, `run` → `guiRun`, `quit` → `guiQuit`, `icon` → `guiIcon`, `onLifecycle` → `guiOnLifecycle`, `unsubscribe` → `guiUnsubscribe`, `draw` → `guiDraw` | `gui_window`, `gui_row`, `gui_column`, `gui_text`, `gui_input`, `gui_read`, `gui_button`, `gui_after`, `gui_run`, `gui_quit`, `gui_icon`, `gui_on_lifecycle`, `gui_unsubscribe`, `gui_draw` |
| `std::json` | `parse` → `jsonParse`, `stringify` → `jsonStringify`, `decode` → `jsonDecode`, `prepare` → `jsonPrepare` | `service_json_parse`, `service_json_stringify`, `service_json_decode` |
| `std::text` | `codePointAt` → `textCodePointAt` | `text_code_point_at` |
| `std::text` | `fromCodePoint` → `textFromCodePoint` | `text_from_code_point` |
| `std::math` | `intDiv` | `int_div` |
| `std::math` | `sqrt` → `mathSqrt` | `float_sqrt` |
| `std::math` | `sin` → `mathSin`, `cos` → `mathCos` | `float_sin`, `float_cos` |
| `std::math` | `exp` → `mathExp` | `float_exp` |
| `std::math` | `atan2` → `mathAtan2`, `acos` → `mathAcos` | `float_atan2`, `float_acos` |
| `std::math` | `floor` → `mathFloor` | `float_floor` |
| `std::math` | `abs` → `mathAbs`, `max` → `mathMax` | `int_abs`, `float_abs`, `int_max`, `float_max` |
| `std::math` | `clamp` → `mathClamp` | `int_clamp`, `float_clamp` |
| `std::os` | `name` → `osName`, `architecture` → `osArchitecture`, `cwd` → `osWorkingDirectory` | `os_name`, `os_architecture`, `working_directory` |
| `std::process` | `env` → `processEnv`, `run` → `processRun`, `json` → `jsonParse`, `stringify` → `jsonStringify` | `process_env`, `process_run`, `service_json_parse`, `service_json_stringify` |
| `std::slog` | `info` → `slogInfo`, `warn` → `slogWarn`, `error` → `slogError` | `service_info` / `service_info_fields`, `service_warn` / `service_warn_fields`, `service_error` / `service_error_fields` |
| `std::terminal` | `interactive` → `terminalIsInteractive`, `supportsColor` → `terminalSupportsColor` | `terminal_interactive`, `terminal_color` |
| `std::toml` | `parse` → `tomlParse`, `stringify` → `tomlStringify` | `service_toml_parse`, `service_toml_stringify` |
| `std::xml` | `parse` → `xmlParse`, `stringify` → `xmlStringify` | `service_xml_parse`, `service_xml_stringify` |

The compiler's [core](../crates/kyna-compiler/src/frontend/builtins.rs),
[service](../crates/kyna-compiler/src/frontend/service_builtins.rs), and
[additional](../crates/kyna-compiler/src/frontend/extra_builtins.rs) builtin
tables define the signatures and dispatch for the library members in this catalog.

### Compatibility

The existing injected namespaces remain available as fallback names when
ordinary name lookup finds no binding. That includes `fs` for existing
filesystem code and `http` for existing client and server code. Their current
members and the global built-ins remain available without a `use` declaration.
`std::io` is the explicit path for filesystem operations. Its `copy` and
`std::http`'s `get` expose the existing global `copyFile` and `httpGet`
operations respectively.

An explicit `use` binds a read-only namespace in the same scope as an
`import`. Two explicit imports in the same file must bind distinct names.
An explicit binding can take the same name as an injected fallback.
An unknown library name produces `K4004`, and an unknown member produces
`KSEM2404`. Duplicate bindings and writes to an imported namespace produce
`K4003`. See
[colliding names](./modules.md#bundled-libraries-and-colliding-names) for
examples.

The REPL accepts bundled imports as submissions. The alias is available in
later submissions until the session is reset.

## Current built-ins

Kyna includes the following standard-library functions.

- `print(value, ...)`, `log(value, ...)`, `console.log(value, ...)`, `logColor(color, message)`, and `typeOf(value)`
- Structured backend logging: `slogInfo(message, fields?)`, `slogWarn`, `slogError`, and the `slog.info` / `slog.warn` / `slog.error` object (JSON lines). Prefer these over `print` in services.
- `utf8Encode`, `utf8Decode`, `bytesFromArray`, `bytesToArray` and `len(bytes)` for [immutable buffers](language-spec.md#immutable-bytes)
- `schedule`, `cancel`, `yieldTask`, `runNext`, `runTasks` and `delay` for [cooperative scheduling](type-system.md#tagged-results-and-deferred-calls)
- `len`, `push`, `pop`, and `keys` for arrays, strings, and closed objects
- Queue helpers: `createQueue()`, `enqueue(queue, value)`, `dequeue(queue)`, `peekQueue(queue)`, `queueIsEmpty(queue)`
- `textContains`, `textFind`, `textSlice`, `textReplace`, `textSplit`, `textTrim`, `textLower`, and `textUpper` for UTF-8 text; indices and `len(string)` count Unicode code points rather than bytes
- `readFileAsync`, `writeFileAsync` and `fetchAsync` return futures. The namespace forms are `fs.readAsync`, `fs.writeAsync` and `http.fetchAsync`.
- `readFile(path)`, `writeFile(path, content)`, `readJsonFile(path)`, and `writeJsonFile(path, value)`
- `copyFile(source, destination)` streams bytes in 64KiB chunks (does not load the whole file)
- `createDirectory(path)`, `fileExists(path)`, `removePath(path)`, and `listDirectory(path)`
- `fs.read`, `fs.write`, `fs.readJson`, `fs.writeJson`, `fs.createDirectory`, `fs.exists`, `fs.remove`, and `fs.list`
- `processRun(command)`, `build(command)`, `processEnv(name)`, `sleep(milliseconds)`, `wait(milliseconds)`, and `timeSleep(milliseconds)`
- `clockMs()` and `timeNow()` for monotonic millisecond and nanosecond timestamps, plus `measure(fn)` and `profileLog(label, value)` for timing code
- `os.name()`, `os.architecture()`, `os.cwd()`, `terminal.interactive()`, and `terminal.supportsColor()` through the injected host-information capability
- `http.request(url, options?)` via `use std::http;` for a [structured HTTP request outcome](networking.md). Existing client aliases follow the [migration guide](networking.md#migrating-existing-http-clients).
- `parseIP(text)` returns a canonical IPv4 string or `null` when the text is not a valid address
- `jsonParse`, `jsonStringify`, `process.json`, `process.stringify`, `process.run`, and `process.env`
- `toml.parse`, `toml.stringify`, `xml.parse`, and `xml.stringify`, with canonical
  `tomlParse`, `tomlStringify`, `xmlParse`, and `xmlStringify` aliases
- `filter`, `map`, `reduce`, `find`, `any`, `all`, `unique`, `bubbleSort`, `sort`, and `call`
- `cryptoSha256(data)` returning the lowercase hex SHA-256 digest of a string
- `createApiStore(records)` for an in-memory CRUD store with `list`, `get`, `create`, `update`, and `remove`
- `db.query(connection, sql, parameters?)` and `db.execute(...)` for parameterized PostgreSQL operations
- `error(message)` for language errors caught by `try`/`catch`
- `collectGarbage()` and `gcStats()` for heap diagnostics

Collection callbacks and comparators share the active runtime heap and preserve mutable captures. The host services crate implements HTTP with ureq and rustls, PostgreSQL with the postgres driver, and TOML, XML and JSON with Rust libraries. Format parsing and serialization return ordinary Kyna values. See the [networking guide](networking.md), [database guide](database.md) and [examples](../examples/language/) for usage.

### Mapping, filtering, and reducing arrays

- `map(values, transform)` and `values.map(transform)` call
  `transform(value[, index])` and return an array of the callback's result type.
- `filter(values, keep)` and `values.filter(keep)` call `keep(value[, index])`.
  The predicate returns a `bool`. The result contains the retained elements
  in input order and preserves the input element type.
- `reduce(values, combine, initial)` and `values.reduce(combine, initial)` call
  `combine(accumulator, value[, index])`. The callback receives the accumulated
  value before the current element and returns the next accumulator. Both the
  callback result and the reduction result have the initial accumulator's type.

The optional index is a zero-based `int`. Known callback signatures are checked
against the supplied arguments. For an empty array, no callback runs. Mapping
and filtering return a new empty array, and reducing returns the initial value.

See the [algorithms guide](algorithms.md) for `find` on unsorted arrays,
binary search on sorted arrays, and preorder traversal of records.

### Sorting

`sort(values)` sorts numbers in ascending numeric order and strings in
ascending lexicographic order. Integers and floats can appear together. NaNs
sort after other numbers and tie with one another. Empty arrays are valid.
Mixing strings with numbers or including any other type raises `KCOL1007`,
even when the array contains just one unsupported value.

`sort(values, comesAfter)` uses a two-argument callback. A truthy result from
`comesAfter(left, right)` means `left` should come after `right`. If both argument
orders give a falsy result, the values tie. Use a consistent, transitive
ordering, such as `left > right` for ascending numbers or `left < right` for
descending numbers. Use strict comparisons so equal keys tie. The callback
can order objects by a typed field or handle mixed element types. It may be
called in either direction and multiple times. Keep ordering keys fixed while
sorting.

Both forms preserve the input element type and are stable. Values that tie
keep their input order. The result is a new outer array, and sorting leaves
the input array's order unchanged. An empty array returns a new empty array
without invoking a comparator.
Nested arrays and objects are shared with the input. `bubbleSort` is a
compatibility alias for both forms of `sort`, with no algorithm guarantee.

Run [the sorting example](../examples/standard_library/sorting.kyna) with
`ky run examples/standard_library/sorting.kyna` to see ascending and descending
numbers, records sorted by a typed price field with ties in input order, and
the original arrays.

### Numeric operations

`intDiv(a: int, b: int): int` divides integers exactly and truncates toward zero. With `use std::math;`, `math.intDiv(-7, 2)` returns `-3`. A zero divisor raises `KRT2201`. Dividing the minimum integer by `-1` raises `KRT2204`. The `/` operator still produces a floating-point result.

`math.sqrt(value: float): float` computes the floating-point square root. Negative inputs other than negative zero produce NaN.

`math.sin(angle: float): float` and `math.cos(angle: float): float` take radians. Infinite and NaN inputs yield NaN. Rounding can vary between targets. The WebAssembly tests compare representative finite angles against JavaScript within 1e-12 absolute error. See [#96](https://github.com/qentrah/Kyna/issues/96).

`math.clamp(value, low, high)` returns the nearest endpoint for out-of-range values and preserves values inside the inclusive interval. Use three integers or three floats. The result keeps that type and integer comparisons retain all 64 bits. At least one argument must have a known numeric type. Dynamic operands are checked at runtime. Use an explicitly typed wrapper to pass this overloaded operation as a callback.

Reversed limits or NaN limits raise `KRT2205` in native code and the REPL and trap in standalone Wasm. Infinite bounds are valid. A NaN value propagates through a valid interval. See [#97](https://github.com/qentrah/Kyna/issues/97).

```kyna
use std::math as m;
const phase = 1.5707963267948966;
print(m.sin(phase), m.cos(0.0));
print(m.clamp(1.2, 0.0, 1.0), m.clamp(12, 0, 10));
```

### Exponential decay

[`math.exp(x: float): float`](https://github.com/qentrah/Kyna/issues/105) computes e raised to x. It uses Rust's floating-point exponential in native programs, the REPL and standalone Wasm. No host math import or custom polynomial is needed. Overflow returns positive infinity, sufficiently negative inputs round to zero, and NaN propagates.

```kyna
fn decay(rate: float, elapsed: float): float {
    return math.exp(-rate * elapsed);
}
print(decay(4.0, 0.25));  # 0.367879
```

Use `mathExp(x)` for a direct call or `m.exp(x)` after `use std::math as m;`.

### Vector math

These [vector operations](https://github.com/qentrah/Kyna/issues/99) are available in native programs, the REPL and standalone WebAssembly. They replace hand-written angle approximations and rounding helpers.

| Call | Result |
| --- | --- |
| `math.atan2(y, x)` | Signed angle in radians from the positive x-axis, from −π to π. Both inputs are floats. Pass y first. |
| `math.acos(x)` | Angle in radians from 0 to π for a float in [−1, 1]. Returns NaN outside that interval. |
| `math.floor(x)` | The greatest integer no larger than x, returned as a float. For example, −1.2 rounds to −2.0. |
| `math.abs(x)` | Magnitude of an int or float, preserving its type. The minimum signed 64-bit integer overflows with `KRT2204` or traps in Wasm. |
| `math.max(a, b)` | Larger of two ints or two floats. A NaN propagates. Positive zero wins a tie with negative zero. |

Use a typed wrapper when passing an overloaded operation as a callback. As with clamp, at least one operand must have a known numeric type.

```kyna
fn heading(x: float, y: float): float {
    return math.atan2(y, x);
}
print(heading(-1.0, 1.0));  # 2.35619
print(math.floor(-1.2), math.max(math.abs(-7), 3));  # -2 7
```

### Constructing Unicode text

[`text.fromCodePoint(n: int): str`](https://github.com/qentrah/Kyna/issues/100) constructs one Unicode scalar as UTF-8. Use `textFromCodePoint(n)` for the direct spelling or import `std::text` under an alias. The name `str` denotes a type.

```kyna
use std::text as unicode;
print(unicode.fromCodePoint(65) + unicode.fromCodePoint(128578));  # A🙂
print(len(textFromCodePoint(0)));  # 1
```

Valid inputs are U+0000 through U+D7FF and U+E000 through U+10FFFF. A combining mark counts as its own scalar. The function does no normalization. Negative integers, UTF-16 surrogate values and integers above 1114111 raise `KTEXT2005` in native programs and the REPL. Invalid inputs trap in standalone WebAssembly.

### Reading Unicode text

[`text.codePointAt(s: str, index: int): int`](https://github.com/qentrah/Kyna/issues/101) reads one Unicode scalar using the same coordinates as `textSlice`. Indices start at zero. Negative indices count from the end. A combining mark has its own index.

```kyna
print(text.codePointAt("A🙂", 1));  # 128578
print(textCodePointAt("A🙂", -2));  # 65
```

For nonempty text, valid indices run from `-len(s)` through `len(s) - 1`. An empty string has no valid index. An invalid index raises `KTEXT2006` in native programs and the REPL and traps in standalone Wasm. Repeated indexed reads can rescan UTF-8 prefixes, so use this API for individual lookups and short labels.

### Finding a substring

[`textFind(text: str, part: str): int?`](https://github.com/qentrah/Kyna/issues/102) returns the first match's zero-based Unicode scalar index. An empty search string matches at zero. A missing match returns `null`.

```kyna
fn position(part: str): int? { return textFind("🙂Az", part); }
print(position("A"));  # 1
print(position("B") == null);  # true
```

Older compilers typed the result as `any`, so returning a miss directly as `int` could raise `KRT2200` or trap in Wasm. Change such a return type to `int?`. For a standalone Wasm export that only needs a presence check, return `textContains(text, part)` as `bool`. Guard the match before doing arithmetic on its index. For character codes, use [`text.codePointAt`](#reading-unicode-text) instead of searching an ASCII table.
