use crate::{json, Data, Result};
use bytes::BytesMut;
use postgres::config::SslMode;
use postgres::{
    fallible_iterator::FallibleIterator,
    types::{Format, IsNull, ToSql, Type},
};
use rustls::{ClientConfig, RootCertStore};
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use tokio_postgres_rustls::MakeRustlsConnect;

thread_local! {
    // Client::drop drives Tokio. Register the client's thread-local destructor
    // only after the first connection has initialized Tokio on this thread,
    // so the client shuts down first. Cell<bool> needs no destructor.
    static INITIALIZED: Cell<bool> = const { Cell::new(false) };
    // At most one idle backend per worker, including interactive sessions.
    static IDLE: RefCell<Option<(String, postgres::Client)>> = const { RefCell::new(None) };
}

fn tls_connector() -> Result<MakeRustlsConnect> {
    static TLS: OnceLock<Result<MakeRustlsConnect>> = OnceLock::new();
    TLS.get_or_init(|| {
        let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let config = ClientConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| ("KDB2001", e.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();
        Ok(MakeRustlsConnect::new(config))
    })
    .clone()
}

fn checkout(connection: &str) -> Result<(String, postgres::Client)> {
    if let Some((key, mut client)) = INITIALIZED.get().then(|| IDLE.take()).flatten() {
        // Probe before submitting SQL. Never replay a potentially committed write.
        if key == connection && client.check_connection().is_ok() {
            return Ok((key, client));
        }
    }
    let config = connection
        .parse::<postgres::Config>()
        .map_err(|e| ("KDB2001", format!("database configuration error: {e}")))?;
    let client = if config.get_ssl_mode() == SslMode::Disable {
        config.connect(postgres::NoTls)
    } else {
        config.connect(tls_connector()?)
    }
    .map_err(|e| ("KDB2001", format!("database connect error: {e}")))?;
    Ok((connection.to_owned(), client))
}

#[derive(Debug)]
struct Parameter(Option<String>);
impl ToSql for Parameter {
    fn to_sql(
        &self,
        _: &Type,
        out: &mut BytesMut,
    ) -> std::result::Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
        if let Some(s) = &self.0 {
            out.extend_from_slice(s.as_bytes());
            Ok(IsNull::No)
        } else {
            Ok(IsNull::Yes)
        }
    }
    fn accepts(_: &Type) -> bool {
        true
    }
    fn encode_format(&self, _: &Type) -> Format {
        Format::Text
    }
    postgres_types::to_sql_checked!();
}

fn execute_error(e: postgres::Error) -> (&'static str, String) {
    let message = e
        .as_db_error()
        .map(|d| format!("{} ({})", d.message(), d.code().code()))
        .unwrap_or_else(|| e.to_string());
    ("KDB2001", format!("database execute error: {message}"))
}

pub fn query(connection: &str, sql: &str, values: &Data) -> Result<Data> {
    if connection.is_empty() || sql.is_empty() {
        return Err(("KDB2001","database configuration error: database connection string and SQL statement must not be empty".into()));
    }
    if connection.starts_with("sqlite:") {
        return crate::sqlite::query(connection, sql, values);
    }
    let params = values
        .as_array()
        .ok_or(("KDB1001", "database parameters must be an array".into()))?
        .iter()
        .map(|v| match v {
            Data::Null => Ok(Parameter(None)),
            Data::String(s) => Ok(Parameter(Some(s.clone()))),
            Data::Number(_) | Data::Bool(_) => Ok(Parameter(Some(v.to_string()))),
            _ => Err((
                "KDB1002",
                "database parameters must be scalar values".into(),
            )),
        })
        .collect::<Result<Vec<_>>>()?;
    let (key, mut client) = checkout(connection)?;
    let data = execute(&mut client, sql, &params)?;
    // DISCARD ALL clears temporary objects, settings, locks and prepared
    // statements. It fails in an open transaction, so drop that connection
    // (rolling back) as well as any connection that cannot be reset.
    if client.batch_execute("DISCARD ALL").is_ok() {
        client.clear_type_cache();
        IDLE.set(Some((key, client)));
        INITIALIZED.set(true);
    }
    Ok(data)
}

fn execute(client: &mut postgres::Client, sql: &str, params: &[Parameter]) -> Result<Data> {
    let mut result = client
        .query_raw(sql, params.iter())
        .map_err(execute_error)?;
    let mut rows = vec![];
    while let Some(row) = result.next().map_err(execute_error)? {
        let mut object = serde_json::Map::new();
        for (i, c) in row.columns().iter().enumerate() {
            macro_rules! scalar {
                ($t:ty) => {
                    json!(row.try_get::<_, Option<$t>>(i).map_err(execute_error)?)
                };
            }
            let value = match *c.type_() {
                Type::INT2 => scalar!(i16),
                Type::INT4 => scalar!(i32),
                Type::INT8 => scalar!(i64),
                Type::BOOL => scalar!(bool),
                Type::FLOAT4 => scalar!(f32),
                Type::FLOAT8 => scalar!(f64),
                Type::OID => scalar!(u32),
                Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::UNKNOWN => {
                    scalar!(String)
                }
                _ => {
                    return Err((
                        "KDB2001",
                        format!(
                        "unsupported PostgreSQL result type '{}' in '{}'; cast this column to text",
                        c.type_(),
                        c.name()
                    ),
                    ))
                }
            };
            object.insert(c.name().to_owned(), value);
        }
        rows.push(Data::Object(object));
    }
    let affected = result.rows_affected().unwrap_or(0);
    // The driver exposes the affected row count, but only the SQL statement provides the operation.
    let mut words = sql.split_whitespace().map(str::to_ascii_uppercase);
    let verb = words.next().unwrap_or_default();
    let tag = match verb.as_str() {
        "INSERT" => format!("INSERT 0 {affected}"),
        "SELECT" | "UPDATE" | "DELETE" | "MERGE" | "MOVE" | "FETCH" | "COPY" => {
            format!("{verb} {affected}")
        }
        "CREATE" | "ALTER" | "DROP" => format!("{verb} {}", words.next().unwrap_or_default()),
        _ => verb,
    };
    Ok(json!({"rows":rows,"affectedRows":affected,"command":tag}))
}
