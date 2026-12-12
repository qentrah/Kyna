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

fn statement(db: &Connection, sql: &str, params: &Data) -> Result<Data> {
    let values = params
        .as_array()
        .ok_or(("KDB1001", "database parameters must be an array".into()))?
        .iter()
        .map(parameter)
        .collect::<Result<Vec<_>>>()?;
    let mut batch = Batch::new(db, sql);
    let mut stmt = batch
        .next()
        .map_err(failure)?
        .ok_or(("KDB2001", "empty SQLite statement".into()))?;
    if batch.next().map_err(failure)?.is_some() {
        return Err((
            "KDB2001",
            "expected one statement per SQLite operation".into(),
        ));
    }
    let mut rows = vec![];
    let params = params_from_iter(values);
    let affected = if stmt.column_count() == 0 {
        stmt.execute(params).map_err(failure)? as u64
    } else {
        let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let read = stmt.readonly();
        let mut cursor = stmt.query(params).map_err(failure)?;
        while let Some(row) = cursor.next().map_err(failure)? {
            let mut item = serde_json::Map::new();
            for (i, name) in names.iter().enumerate() {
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
                item.insert(name.clone(), value);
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
