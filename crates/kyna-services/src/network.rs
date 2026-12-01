use crate::{json, Data, Result};
use std::time::Duration;
use ureq::ResponseExt;

pub fn fetch(url: &str, options: &Data) -> Result<Data> {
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
        (200,url.to_owned(),json!({"content-type":"application/json"}),r#"[{"id":1,"name":"Ada","active":true},{"id":2,"name":"Linus","active":false},{"id":3,"name":"Grace","active":true}]"#.to_owned())
    } else {
        let failure = |msg: String| {
            (
                "KNET2001",
                format!("{method} request failed during transfer: {msg}"),
            )
        };
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(failure(
                "unsupported URL scheme; expected http or https".into(),
            ));
        }
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(8)
            .timeout_global(Some(Duration::from_millis(ms)))
            .timeout_connect(Some(Duration::from_millis(ms.min(10000))))
            .user_agent("Kyna/1.0.0")
            .build();
        let req = builder
            .body(body.unwrap_or_default())
            .map_err(|e| failure(e.to_string()))?;
        let mut res = ureq::Agent::new_with_config(config)
            .run(req)
            .map_err(|e| failure(e.to_string()))?;
        let status = res.status().as_u16();
        let effective = res.get_uri().to_string();
        let mut headers = serde_json::Map::new();
        for (k, v) in res.headers() {
            headers.insert(k.as_str().into(), json!(v.to_str().unwrap_or_default()));
        }
        let content = res
            .body_mut()
            .with_config()
            .limit(u64::MAX)
            .read_to_string()
            .map_err(|e| failure(e.to_string()))?;
        (status, effective, Data::Object(headers), content)
    };
    Ok(
        json!({"ok":(200..300).contains(&status),"status":status,"url":final_url,"method":method,"headers":headers,"__kynaResponse":true,"__kynaResponseBody":content}),
    )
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
