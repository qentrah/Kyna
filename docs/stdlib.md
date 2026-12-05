# Standard library

Kyna includes the following standard-library functions.

- `print(value, ...)`, `log(value, ...)`, `console.log(value, ...)`, `logColor(color, message)`, and `typeOf(value)`
- Structured backend logging: `slogInfo(message, fields?)`, `slogWarn`, `slogError`, and the `slog.info` / `slog.warn` / `slog.error` object (JSON lines). Prefer these over `print` in services.
- `len`, `push`, `pop`, and `keys` for arrays, strings, and closed objects
- Queue helpers: `createQueue()`, `enqueue(queue, value)`, `dequeue(queue)`, `peekQueue(queue)`, `queueIsEmpty(queue)`
- `textContains`, `textFind`, `textSlice`, `textReplace`, `textSplit`, `textTrim`, `textLower`, and `textUpper` for UTF-8 text; indices and `len(string)` count Unicode code points rather than bytes
- `readFile(path)`, `writeFile(path, content)`, `readJsonFile(path)`, and `writeJsonFile(path, value)`
- `copyFile(source, destination)` streams bytes in 64KiB chunks (does not load the whole file)
- `createDirectory(path)`, `fileExists(path)`, `removePath(path)`, and `listDirectory(path)`
- `fs.read`, `fs.write`, `fs.readJson`, `fs.writeJson`, `fs.createDirectory`, `fs.exists`, `fs.remove`, and `fs.list`
- `processRun(command)`, `build(command)`, `processEnv(name)`, `sleep(milliseconds)`, `wait(milliseconds)`, and `timeSleep(milliseconds)`
- `clockMs()` and `timeNow()` for monotonic millisecond and nanosecond timestamps, plus `measure(fn)` and `profileLog(label, value)` for timing code
- `os.name()`, `os.architecture()`, `os.cwd()`, `terminal.interactive()`, and `terminal.supportsColor()` through the injected host-information capability
- `httpGet(url)` for a raw response body and `fetch(url)` for a response object with `ok`, `status`, `url`, `text()`, and `json()`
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

### Sorting

`sort(values)` sorts numbers in ascending numeric order and strings in
ascending lexicographic order. Integers and floats can appear together. NaNs
sort after other numbers and tie with one another. Empty arrays are valid.
Mixing strings with numbers or including any other type raises `KCOL1007`,
even when the array contains just one unsupported value.

`sort(values, comesBefore)` uses a two-argument callback. A truthy result from
`comesBefore(left, right)` means `left` comes before `right`. If both argument
orders give a falsy result, the values tie. Use a consistent, transitive
ordering, such as `left < right` for ascending numbers or `left > right` for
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

### Square root

`math.sqrt(value: float): float` computes the floating-point square root. Negative inputs other than negative zero produce NaN.
