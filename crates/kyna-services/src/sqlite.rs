//! File-backed SQLite. A transaction owns one connection for its entire batch.
use crate::{json, Data, Error, Result};
use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::Value;
use rusqlite::{params_from_iter, Batch, Connection, OpenFlags};

fn failure(error: rusqlite::Error) -> Error {
    ("KDB2001", format!("SQLite: {error}"))
}

fn open(url: &str) -> Result<Connection> {
    let path = url
        .strip_prefix("sqlite:")
        .filter(|s| !s.is_empty() && *s != ":memory:")
        .ok_or((
            "KDB2001",
            "expected sqlite: followed by a database file path".into(),
        ))?;
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .map_err(failure)?;
    db.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(failure)?;
    Ok(db)
}

fn parameter(value: &Data) -> Result<Value> {
    match value {
        Data::Null => Ok(Value::Null),
        Data::Bool(b) => Ok(Value::Integer(i64::from(*b))),
        Data::String(s) => Ok(Value::Text(s.clone())),
        Data::Number(n) if n.is_i64() => Ok(Value::Integer(n.as_i64().unwrap())),
        Data::Number(n) if n.is_f64() => Ok(Value::Real(n.as_f64().unwrap())),
        _ => Err(("KDB1002", "expected a scalar SQLite parameter".into())),
    }
}

fn statement_error(error: rusqlite::Error) -> Error {
    match error {
        rusqlite::Error::Empty => ("KDB2001", "empty SQLite statement".into()),
        rusqlite::Error::MultipleStatement => (
            "KDB2001",
            "expected one statement per SQLite operation".into(),
        ),
        other => failure(other),
    }
}

fn statement(db: &Connection, sql: &str, params: &Data) -> Result<Data> {
    let values = params
        .as_array()
        .ok_or(("KDB1001", "database parameters must be an array".into()))?
        .iter()
        .map(parameter)
        .collect::<Result<Vec<_>>>()?;
    // Keep the original batch validation for possible statement lists. The
    // cache also trims Unicode whitespace, which SQLite itself does not.
    let (mut cached, mut fresh);
    let trimmed = sql.trim_ascii();
    let body = trimmed.strip_suffix(';').unwrap_or(trimmed);
    let stmt = if !body.contains(';') && sql.trim() == trimmed {
        cached = db.prepare_cached(sql).map_err(statement_error)?;
        &mut *cached
    } else {
        let mut batch = Batch::new(db, sql);
        fresh = batch
            .next()
            .map_err(failure)?
            .ok_or_else(|| statement_error(rusqlite::Error::Empty))?;
        if batch.next().map_err(failure)?.is_some() {
            return Err(statement_error(rusqlite::Error::MultipleStatement));
        }
        &mut fresh
    };
    let mut rows = vec![];
    let params = params_from_iter(values);
    let affected = if stmt.column_count() == 0 {
        stmt.execute(params).map_err(failure)? as u64
    } else {
        let read = stmt.readonly();
        let mut cursor = stmt.query(params).map_err(failure)?;
        while let Some(row) = cursor.next().map_err(failure)? {
            let mut item = serde_json::Map::new();
            // SQLite can recompile at first step after an external schema change.
            for (i, name) in row.as_ref().column_names().enumerate() {
                let value = match row.get::<_, Value>(i).map_err(failure)? {
                    Value::Null => Data::Null,
                    Value::Integer(n) => n.into(),
                    Value::Real(n) if n.is_finite() => n.into(),
                    Value::Text(s) => s.into(),
                    _ => {
                        return Err((
                            "KDB2001",
                            "unsupported SQLite value, convert the column to text".into(),
                        ))
                    }
                };
                item.insert(name.to_owned(), value);
            }
            rows.push(Data::Object(item));
        }
        if read {
            rows.len() as u64
        } else {
            db.changes()
        }
    };
    let command = sql
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    Ok(json!({"rows":rows,"affectedRows":affected,"command":command}))
}

fn authorize(ctx: AuthContext<'_>) -> Authorization {
    match ctx.action {
        AuthAction::Transaction { .. } | AuthAction::Savepoint { .. } => Authorization::Deny,
        _ => Authorization::Allow,
    }
}

#[cfg(unix)]
struct Reader {
    db: Connection,
    clean: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(unix)]
impl Reader {
    fn open(url: &str) -> Result<Self> {
        let mut db = open(url)?;
        let clean = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let flag = clean.clone();
        db.authorizer(Some(move |ctx: AuthContext<'_>| {
            // Only plain reads leave no per-connection state. In particular
            // PRAGMA, ATTACH, temp tables and last_insert_rowid must not leak.
            if !matches!(
                ctx.action,
                AuthAction::Select
                    | AuthAction::Read { .. }
                    | AuthAction::Function { .. }
                    | AuthAction::Recursive
            ) {
                flag.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            authorize(ctx)
        }))
        .map_err(failure)?;
        Ok(Self { db, clean })
    }

    fn matches(&self, url: &str) -> bool {
        let Some(path) = url.strip_prefix("sqlite:") else {
            return false;
        };
        let Some(original) = self.db.path() else {
            return false;
        };
        let mut moved = -1;
        std::fs::canonicalize(path).is_ok_and(|p| p == std::path::Path::new(original))
            && self
                .db
                .file_control(
                    rusqlite::DEFAULT_NAME,
                    rusqlite::FileControl::HasMoved(&mut moved),
                )
                .is_ok()
            && moved == 0
    }
}

#[cfg(unix)]
pub(crate) fn query(url: &str, sql: &str, params: &Data) -> Result<Data> {
    thread_local! {
        static IDLE: std::cell::RefCell<Option<Reader>> = const { std::cell::RefCell::new(None) };
    }
    let reader = match IDLE.take().filter(|r| r.matches(url)) {
        Some(reader) => reader,
        None => Reader::open(url)?,
    };
    let data = statement(&reader.db, sql, params)?;
    if reader.clean.load(std::sync::atomic::Ordering::Relaxed) && reader.db.is_autocommit() {
        IDLE.set(Some(reader));
    }
    Ok(data)
}

// Without SQLITE_FCNTL_HAS_MOVED, reopen the path rather than risk a stale handle.
#[cfg(not(unix))]
pub(crate) fn query(url: &str, sql: &str, params: &Data) -> Result<Data> {
    let mut db = open(url)?;
    db.authorizer(Some(authorize)).map_err(failure)?;
    statement(&db, sql, params)
}

pub fn transaction(url: &str, steps: &Data) -> Result<Data> {
    let steps = steps
        .as_array()
        .filter(|s| !s.is_empty())
        .ok_or(("KDB1001", "expected a nonempty array of SQL steps".into()))?;
    let mut db = open(url)?;
    // A failed step drops the connection with its transaction still open.
    // SQLite rolls back automatically. Steps cannot commit the parent batch.
    db.execute_batch("BEGIN").map_err(failure)?;
    db.authorizer(Some(authorize)).map_err(failure)?;
    let mut results = vec![];
    let empty = json!([]);
    for step in steps {
        let sql = step["sql"]
            .as_str()
            .ok_or(("KDB1001", "transaction step requires sql text".into()))?;
        results.push(statement(&db, sql, step.get("params").unwrap_or(&empty))?);
    }
    db.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
        .map_err(failure)?;
    db.execute_batch("COMMIT").map_err(failure)?;
    Ok(json!({"results":results}))
}
