# Database programming

Kyna exposes parameterized SQL through the `db` namespace. The Rust host service uses the postgres driver and rustls.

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

Parameters accept `null`, booleans, numbers, strings, and characters. Values are sent through PostgreSQL parameter binding. Never construct SQL by concatenating untrusted input. The `K2610` lint warns when SQL text is dynamic, and database calls outside `try` produce `K2601`.

Database failures use `KDB2001` and include the operation phase, SQLSTATE/native code, retry classification, source span, and runtime call frame. Connection strings are not included in Kyna's diagnostic message. Applications should obtain credentials from environment or a secret provider rather than committing them to source.

The repository pattern in [`examples/backend/user_repository.kyna`](../examples/backend/user_repository.kyna) is the current ORM integration seam: keep constant SQL and row mapping inside a module, and expose domain functions to callers. Schema generation, migrations, PostgreSQL transaction batches and a first-party typed ORM remain release work.

## PostgreSQL connection reuse

Each runtime thread can retain one idle PostgreSQL connection. The next call must use the same connection string and pass a liveness check. The host sends `DISCARD ALL` after success and clears the driver's type cache. Errors, failed resets and open transactions cause the host to drop the connection. The host never retries a submitted statement. Keep each call independent because settings, prepared statements and temporary tables cannot carry over. The TLS connector is initialized once per process.

A worker can keep its backend and connection string until it switches databases or exits. Account for one idle session per worker when choosing a worker count. Reusing a live connection also means a credential change on the database server takes effect on the next authentication.

## File-backed SQLite

Use a connection string such as `sqlite:harbor.db` for a file in the working directory. The Rust host uses bundled SQLite through rusqlite. No database server is required. See the [runnable example](../examples/backend/sqlite.kyna).

```kyna
include db;
const file = "sqlite:harbor.db";
db.execute(file, "CREATE TABLE IF NOT EXISTS docks(id INTEGER PRIMARY KEY, name TEXT)");
const result = db.transaction(file, [
    {sql: "INSERT OR REPLACE INTO docks VALUES (?1, ?2)", params: [1, "O'Brien"]},
    {sql: "SELECT name FROM docks WHERE id = ?1", params: [1]}
]);
print(result.results[1].rows[0].name);
```

Foreign keys start enabled. On Unix each thread can retain one SQLite connection after a successful ordinary read. The host checks the resolved path and SQLite's file identity before reuse. It drops the connection after writes, settings changes, temporary tables, attachments or failures. Other platforms reopen the file for each call. Repeated statements can use the driver's bounded prepared statement cache.

A nonempty transaction batch uses its own connection, returns the ordered statement results and rolls back on failure. Each entry accepts one SQL statement with an optional array of scalar parameters. Transaction control statements are reserved for the host. The transaction API currently accepts SQLite paths only. In-memory databases are excluded because calls can use different connections.

Boolean parameters become integers. Text, finite real values, signed integers and null are supported. Convert binary results to text with SQLite's hex function. Invalid batches or parameters use KDB1001 or KDB1002. Database errors use KDB2001. Run the example in a disposable directory because it creates a file and replaces row 1.
