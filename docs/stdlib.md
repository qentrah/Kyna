# Standard library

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
- `httpGet(url)` for a raw response body and `fetch(url)` for a response object with `ok`, `status`, `url`, `text()`, and `json()`
- `parseIP(text)` returns a canonical IPv4 or IPv6 string or `null` when the text is not a valid address
- `jsonParse`, `jsonStringify`, `process.json`, `process.stringify`, `process.run`, and `process.env`. JSON integer tokens above the signed maximum through `18446744073709551615` decode as `u64` and serialize without losing precision.
- `toml.parse`, `toml.stringify`, `xml.parse`, and `xml.stringify`, with canonical
  `tomlParse`, `tomlStringify`, `xmlParse`, and `xmlStringify` aliases
- `filter`, `map`, `reduce`, `find`, `any`, `all`, `unique`, `bubbleSort`, `sort`, and `call`
- `cryptoSha256(data)` returning the lowercase hex SHA-256 digest of a string
- `crypto.hmacSha256(key, message)` signs UTF-8 text and returns a lowercase hex tag. `crypto.verifyHmacSha256(key, message, tag)` accepts either hex case and verifies the full tag using a constant-time MAC comparison. Malformed tags return `false`. The global names are `cryptoHmacSha256` and `cryptoVerifyHmacSha256`.
- `createApiStore(records)` for an in-memory CRUD store with `list`, `get`, `create`, `update`, and `remove`
- `db.query(connection, sql, parameters?)` and `db.execute(...)` for parameterized PostgreSQL and SQLite operations
- `db.transaction("sqlite:app.db", steps)` for [atomic SQLite batches](database.md#file-backed-sqlite)
- `error(message)` for language errors caught by `try`/`catch`
- `collectGarbage()` and `gcStats()` for heap diagnostics

Collection callbacks and comparators share the active runtime heap and preserve mutable captures. The host services crate implements HTTP with ureq and rustls, PostgreSQL with the postgres driver, and TOML, XML and JSON with Rust libraries. Format parsing and serialization return ordinary Kyna values. See the [networking guide](networking.md), [database guide](database.md) and [examples](../examples/language/) for usage.

### Square root

`intDiv(a: int, b: int): int` returns the exact signed integer quotient truncated toward zero. After `include math;`, `math.intDiv(-7, 2)` returns `-3`. A zero divisor raises `KRT2201`. Dividing the minimum signed integer by `-1` raises `KRT2204`. The `/` operator still produces a floating-point result.

`math.sqrt(value: float): float` computes the floating-point square root. Negative inputs other than negative zero produce NaN.
