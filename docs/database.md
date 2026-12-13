# Database programming

Kyna exposes parameterized SQL through the `db` namespace. The Rust host uses postgres with rustls or bundled SQLite through rusqlite.

```kyna
const connection = process.env("KYNA_DATABASE_URL");
if (connection == null) {
    error("KYNA_DATABASE_URL is required");
}

try {
    const result = db.query(connection,
        "SELECT id, email, active FROM users WHERE email = $1",
        ["ada@example.test"]);
    console.log(result.rows, result.affectedRows, result.command);
} catch (message) {
    console.log("database operation failed", message);
}
```

`db.query(connection, sql, parameters?)` and `db.execute(...)` return an object containing `rows`, `affectedRows`, and `command`. Every row is a closed Kyna object. PostgreSQL null, boolean, integer, floating-point, and text values become their corresponding Kyna values. Decimal/numeric, JSON, UUID, date, time, and unknown PostgreSQL types remain strings so precision or representation is never changed silently; use `json.parse` for JSON columns.

Parameters accept `null`, booleans, numbers, strings, and characters. Values are sent through PostgreSQL parameter binding. Never construct SQL by concatenating untrusted input. The codes for dynamic SQL (`K2610`) and fallible calls outside `try` (`K2601`) are [reserved in the current checker](diagnostics.md#best-practice-warnings).

PostgreSQL failures use `KDB2001` and include the operation phase, SQLSTATE/native code, retry classification, source span, and runtime call frame. Connection strings are not included in Kyna's diagnostic message. Applications should obtain credentials from environment or a secret provider rather than committing them to source.

The repository pattern in [`examples/backend/user_repository.kyna`](../examples/backend/user_repository.kyna) is the current ORM integration seam: keep constant SQL and row mapping inside a module, and expose domain functions to callers. Schema generation, migrations, connection pooling, PostgreSQL transactions, and a first-party typed ORM remain release work.

## SQLite files

Use `db.query("sqlite:harbor.db", "SELECT ?1 AS name", ["Ada"])` to bind a scalar. Each call opens the file relative to the process working directory. In-memory databases are unsupported. SQLite returns booleans as integers. Convert binary values to text in SQL.

`db.transaction(file, steps)` runs a nonempty array of objects with `sql` and optional `params` on one connection. Each step accepts one statement. Success returns a `results` array in step order. A failed step rolls back the batch. Manual transaction control is rejected. Invalid steps or parameters use KDB1001 or KDB1002 and SQLite errors use KDB2001.

See the [working example](../examples/backend/sqlite.kyna) and [issue #59](https://github.com/qentrah/Kyna/issues/59).
