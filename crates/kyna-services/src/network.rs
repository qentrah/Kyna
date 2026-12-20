use crate::{json, Data, Result};
use std::time::Duration;
use ureq::ResponseExt;

// A runtime thread shares transport connections only. The cookies feature is
// disabled and each call creates its own request, headers and deadline.
thread_local! {
    static HTTP: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(8)
        .user_agent("Kyna/1.0.0")
        .build()
        .into();
}

#[derive(Debug)]
pub struct RequestError {
    pub kind: &'static str,
    pub code: &'static str,
    pub message: String,
}

impl From<crate::Error> for RequestError {
    fn from((code, message): crate::Error) -> Self {
        Self {
            kind: "invalid_request",
            code,
            message,
        }
    }
}

pub fn fetch(url: &str, options: &Data) -> Result<Data> {
    request(url, options).map_err(|error| (error.code, error.message))
}

pub fn request(url: &str, options: &Data) -> std::result::Result<Data, RequestError> {
    transfer(url, options, false)
}

pub fn get_text(url: &str) -> std::result::Result<String, RequestError> {
    match transfer(url, &Data::Object(Default::default()), true)? {
        Data::String(body) => Ok(body),
        _ => unreachable!("body-only transfer returns text"),
    }
}

fn transfer(url: &str, options: &Data, body_only: bool) -> std::result::Result<Data, RequestError> {
    let opts = options.as_object().ok_or((
        "KNET1001",
        "fetch expects a URL and optional request-options object".into(),
    ))?;
    let field = |key: &str| -> Result<Option<&str>> {
        opts.get(key)
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| ("KNET1002", format!("fetch option '{key}' must be a string")))
            })
            .transpose()
    };
    let method = field("method")?.unwrap_or("GET").to_ascii_uppercase();
    let body = field("body")?;
    let ms = match opts.get("timeout") {
        Some(v) => v.as_i64().filter(|v| *v > 0).ok_or((
            "KNET1002",
            "fetch option 'timeout' must be a positive integer".into(),
        ))? as u64,
        None => 30000,
    };
    let mut builder = ureq::http::Request::builder()
        .method(method.as_str())
        .uri(url);
    let mut content_type = false;
    if let Some(headers) = opts.get("headers") {
        for (name, v) in headers.as_object().ok_or((
            "KNET1003",
            "fetch option 'headers' must be an object".into(),
        ))? {
            let text = v.as_str().ok_or_else(|| {
                (
                    "KNET1003",
                    format!("fetch header '{name}' must be a string"),
                )
            })?;
            if name.eq_ignore_ascii_case("content-type") {
                content_type = true;
            }
            builder = builder.header(name, text);
        }
    }
    if body.is_some() && !content_type {
        builder = builder.header("content-type", "application/json");
    }
    let (status, final_url, headers, content) = if url == "mock://kyna/users" {
        let content = r#"[{"id":1,"name":"Ada","active":true},{"id":2,"name":"Linus","active":false},{"id":3,"name":"Grace","active":true}]"#.to_owned();
        if body_only {
            return Ok(Data::String(content));
        }
        (
            200,
            url.to_owned(),
            json!({"content-type":"application/json"}),
            content,
        )
    } else {
        let failure = |kind, msg: String| RequestError {
            kind,
            code: "KNET2001",
            message: format!("{method} request failed during transfer: {msg}"),
        };
        let transfer_failure = |error: ureq::Error| {
            let kind = match &error {
                ureq::Error::BadUri(_) => "invalid_request",
                ureq::Error::Timeout(_) => "timeout",
                ureq::Error::Io(error) if error.kind() == std::io::ErrorKind::TimedOut => "timeout",
                _ => "transport",
            };
            failure(kind, error.to_string())
        };
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(failure(
                "invalid_request",
                "unsupported URL scheme; expected http or https".into(),
            ));
        }
        let req = builder
            .body(body.unwrap_or_default())
            .map_err(|e| failure("invalid_request", e.to_string()))?;
        let mut res = HTTP
            .with(|agent| {
                let request = agent
                    .configure_request(req)
                    .timeout_global(Some(Duration::from_millis(ms)))
                    .timeout_connect(Some(Duration::from_millis(ms.min(10000))))
                    .build();
                agent.run(request)
            })
            .map_err(transfer_failure)?;
        let content = res
            .body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_string()
            .map_err(transfer_failure)?;
        if body_only {
            return Ok(Data::String(content));
        }
        let status = res.status().as_u16();
        let effective = res.get_uri().to_string();
        let mut headers = serde_json::Map::new();
        for (k, v) in res.headers() {
            headers.insert(k.as_str().into(), json!(v.to_str().unwrap_or_default()));
        }
        (status, effective, Data::Object(headers), content)
    };
    // Move the body and header map into the result. json! serializes
    // expressions by reference and would copy them before the host conversion.
    Ok(Data::Object(serde_json::Map::from_iter([
        ("ok".into(), Data::Bool((200..300).contains(&status))),
        ("status".into(), status.into()),
        ("url".into(), Data::String(final_url)),
        ("method".into(), Data::String(method)),
        ("headers".into(), headers),
        ("__kynaResponse".into(), Data::Bool(true)),
        ("__kynaResponseBody".into(), Data::String(content)),
    ])))
}

pub fn parse_ip(s: &str) -> Option<String> {
    let parts = s
        .split('.')
        .map(|p| {
            if p.len() <= 3 && p.bytes().all(|c| c.is_ascii_digit()) {
                p.parse::<u8>().ok()
            } else {
                None
            }
        })
        .collect::<Option<Vec<_>>>()?;
    let octets: [u8; 4] = parts.try_into().ok()?;
    Some(std::net::Ipv4Addr::from(octets).to_string())
}
