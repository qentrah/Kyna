//! Blocking HTTP host. Kyna callbacks run on the calling runtime thread.
use std::{
    collections::BTreeMap,
    io::Read,
    net::{IpAddr, SocketAddr},
};

use tiny_http::{Header, Response, Server};

pub type Fields = BTreeMap<String, String>;
const BODY_LIMIT: usize = 1024 * 1024;

pub struct Incoming {
    pub method: String,
    pub path: String,
    pub query: Fields,
    pub headers: Fields,
    pub body: String,
}

pub struct Outgoing {
    pub status: u16,
    pub body: String,
    pub headers: Fields,
}
impl Outgoing {
    pub fn text(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            body: body.into(),
            headers: Fields::new(),
        }
    }
}

fn decode(input: &str, query: bool) -> String {
    let mut bytes = input.bytes().peekable();
    let mut decoded = Vec::with_capacity(input.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut lookahead = bytes.clone();
            let hex = |v: u8| (v as char).to_digit(16);
            if let (Some(high), Some(low)) = (
                lookahead.next().and_then(hex),
                lookahead.next().and_then(hex),
            ) {
                decoded.push((high * 16 + low) as u8);
                bytes = lookahead;
                continue;
            }
        }
        decoded.push(if query && byte == b'+' { b' ' } else { byte });
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub fn route_params(pattern: &str, path: &str) -> Option<Fields> {
    let mut parts = path.split_terminator('/');
    let mut params = Fields::new();
    for expected in pattern.split_terminator('/') {
        let actual = parts.next()?;
        if let Some(key) = expected.strip_prefix(':') {
            params
                .entry(key.to_owned())
                .or_insert_with(|| decode(actual, false));
        } else if expected != actual {
            return None;
        }
    }
    parts.next().is_none().then_some(params)
}

fn incoming(req: &mut tiny_http::Request) -> Result<Incoming, Outgoing> {
    let oversized = || Outgoing::text(413, "request body is too large");
    if req.body_length().is_some_and(|n| n > BODY_LIMIT) {
        return Err(oversized());
    }
    let mut body = Vec::new();
    req.as_reader()
        .take(BODY_LIMIT as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|_| Outgoing::text(400, "invalid HTTP request"))?;
    if body.len() > BODY_LIMIT {
        return Err(oversized());
    }
    let (path, query) = req.url().split_once('?').unwrap_or((req.url(), ""));
    let mut fields = Fields::new();
    for pair in query.split_terminator('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        fields.insert(decode(key, true), decode(value, true));
    }
    Ok(Incoming {
        method: req.method().as_str().to_owned(),
        path: path.to_owned(),
        query: fields,
        headers: req
            .headers()
            .iter()
            .map(|h| {
                (
                    h.field.as_str().as_str().to_owned(),
                    h.value.as_str().to_owned(),
                )
            })
            .collect(),
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

pub fn listen(host: &str, port: u16, callback: impl Fn(Incoming) -> Outgoing) -> crate::Result<()> {
    let host: IpAddr = host
        .parse()
        .map_err(|_| ("KHTTP2001", format!("invalid bind address '{host}'")))?;
    let server = Server::http(SocketAddr::new(host, port))
        .map_err(|e| ("KHTTP2001", format!("bind {host}:{port}: {e}")))?;
    loop {
        let mut req = server
            .recv()
            .map_err(|e| ("KHTTP2001", format!("accept: {e}")))?;
        let reply = incoming(&mut req)
            .map(&callback)
            .unwrap_or_else(|reply| reply);
        let mut response = Response::from_data(reply.body).with_status_code(reply.status);
        let mut content_type = false;
        for (key, value) in reply.headers {
            if value.contains(['\r', '\n']) || key.contains(['\r', '\n', ':']) {
                continue;
            }
            if let Ok(header) = Header::from_bytes(key.as_bytes(), value.as_bytes()) {
                content_type |= key.eq_ignore_ascii_case("content-type");
                response.add_header(header);
            }
        }
        if !content_type {
            response.add_header(
                Header::from_bytes("Content-Type", "text/plain; charset=utf-8").unwrap(),
            );
        }
        // A client can disconnect before reading the response. Keep accepting new requests.
        let _ = req.respond(response);
    }
}
