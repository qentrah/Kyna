//! HTTP/1.1 host with persistent connections. Kyna callbacks run on the calling runtime thread.
use std::{
    collections::BTreeMap,
    io::{self, IoSlice, Read, Write},
    net::{IpAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};
use ureq::http::{header, HeaderName, HeaderValue, Request, Response};
use ureq_proto::server::{
    state::{ProvideResponse, RecvBody},
    RecvRequestResult, Reply, SendResponseResult,
};

mod body;
mod buffered;
mod checksum;
mod response;
use response::{send, send_standard, write_timed};
mod pending;
mod workers;
pub use body::BodyStream;
use body::Start;
use pending::Pending;
pub use workers::listen_workers;

pub type Fields = BTreeMap<String, String>;
const BODY_LIMIT: usize = 1024 * 1024;

pub struct Incoming {
    pub method: String,
    pub path: String,
    pub query: Fields,
    pub headers: Fields,
    pub body: String,
}

/// Rust handlers default to owned strings. Native Kyna handlers can keep their
/// immutable text alive until the socket write without copying its bytes.
pub struct Outgoing<B = String> {
    pub status: u16,
    pub body: B,
    pub headers: Fields,
    pub binary: Option<std::sync::Arc<[u8]>>,
    pub repeated_headers: Vec<(String, String)>,
}
impl Outgoing {
    pub fn text(status: u16, body: impl Into<String>) -> Self {
        Self::new(status, body.into())
    }
}
impl<B> Outgoing<B> {
    pub fn new(status: u16, body: B) -> Self {
        Self {
            status,
            body,
            headers: Fields::new(),
            binary: None,
            repeated_headers: Vec::new(),
        }
    }

    pub fn map_body<T>(self, convert: impl FnOnce(B) -> T) -> Outgoing<T> {
        Outgoing {
            status: self.status,
            body: convert(self.body),
            headers: self.headers,
            binary: self.binary,
            repeated_headers: self.repeated_headers,
        }
    }
}

pub(crate) fn decode(input: &str, query: bool) -> String {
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

fn incoming(req: Request<()>, headers: Fields) -> Incoming {
    make_request(req.method().as_str(), req.uri(), headers, Vec::new())
}

fn make_request(method: &str, uri: &ureq::http::Uri, headers: Fields, body: Vec<u8>) -> Incoming {
    let mut fields = Fields::new();
    for pair in uri.query().unwrap_or("").split_terminator('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        fields.insert(decode(key, true), decode(value, true));
    }
    Incoming {
        method: method.to_owned(),
        path: uri.path().to_owned(),
        query: fields,
        headers,

        body: String::from_utf8(body)
            .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned()),
    }
}

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const HEADER_LIMIT: usize = 8192;

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))
}

struct Reader {
    stream: TcpStream,
    data: Pending,
    deadline: Instant,
}
impl Reader {
    fn more(&mut self) -> io::Result<()> {
        let mut buffer = [0; 8192];
        let n = self.read_into(&mut buffer)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.data.append(&buffer[..n]);
        Ok(())
    }
    fn read_into(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let timeout = remaining(self.deadline)?;
        match workers::read_ready(&self.stream, buffer) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                self.stream.set_read_timeout(Some(timeout))?;
                self.stream.read(buffer)
            }
            result => result,
        }
    }
    fn receive(&mut self) -> Result<(Start, Incoming, bool), Outgoing> {
        let mut recv = Reply::new().map_err(bad_request)?;
        let (request, headers) = loop {
            let (used, req) = recv.try_request(self.data.unread()).map_err(bad_request)?;
            if let Some(req) = req {
                if used > HEADER_LIMIT {
                    return Err(bad_request(()));
                }
                // Preserve the header spelling used by Kyna object member lookups.
                // The HTTP parser has already validated this exact header section.
                let lines = String::from_utf8_lossy(&self.data.unread()[..used]);
                let headers = lines
                    .lines()
                    .skip(1)
                    .filter_map(|line| line.split_once(':'))
                    .map(|(k, v)| (k.to_owned(), v.trim().to_owned()))
                    .collect();
                self.data.consume(used);
                break (req, headers);
            }
            if self.data.unread().len() >= HEADER_LIMIT {
                return Err(bad_request(()));
            }
            self.more().map_err(bad_request)?;
        };
        let fields = request.headers();
        let length = fields
            .get(header::CONTENT_LENGTH)
            .map(|v| {
                v.to_str()
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or_else(|| bad_request(()))
            })
            .transpose()?;
        let transfer = fields.get(header::TRANSFER_ENCODING);
        if fields.get_all(header::CONTENT_LENGTH).iter().count() > 1
            || fields.get_all(header::TRANSFER_ENCODING).iter().count() > 1
            || transfer
                .is_some_and(|v| length.is_some() || !v.as_bytes().eq_ignore_ascii_case(b"chunked"))
        {
            return Err(bad_request(()));
        }
        if length.is_some_and(|n| n > BODY_LIMIT as u64) {
            return Err(too_large());
        }
        let keep = request.version() == ureq::http::Version::HTTP_11
            && !fields.get_all(header::CONNECTION).iter().any(|v| {
                v.to_str().map_or(true, |tokens| {
                    tokens
                        .split(',')
                        .any(|t| t.trim().eq_ignore_ascii_case("close"))
                })
            });
        let start = match recv.proceed().ok_or_else(|| bad_request(()))? {
            RecvRequestResult::ProvideResponse(reply) => {
                if length.unwrap_or(0) != 0 || transfer.is_some() {
                    return Err(bad_request(()));
                }
                Start::Empty(reply)
            }
            RecvRequestResult::RecvBody(body) => Start::Body(body),
            RecvRequestResult::Send100(reply) => {
                let mut buf = [0; 128];
                let (n, body) = reply.accept(&mut buf).map_err(bad_request)?;
                self.stream
                    .set_write_timeout(Some(remaining(self.deadline).map_err(bad_request)?))
                    .map_err(bad_request)?;
                self.stream.write_all(&buf[..n]).map_err(bad_request)?;
                Start::Body(body)
            }
        };
        Ok((start, incoming(request, headers), keep))
    }
}
fn bad_request<T>(_: T) -> Outgoing {
    Outgoing::text(400, "invalid HTTP request")
}
fn too_large() -> Outgoing {
    Outgoing::text(413, "request body is too large")
}

#[cfg(test)]
fn connection(
    stream: &mut TcpStream,
    timeout: Duration,
    streaming: bool,
    callback: &impl Fn(Incoming, Option<BodyStream>) -> Outgoing,
) -> io::Result<()> {
    let mut reader = Reader {
        stream: stream.try_clone()?,
        data: Pending::default(),
        deadline: Instant::now() + timeout,
    };
    serve_one(&mut reader, false, streaming, callback).map(|_| ())
}

fn serve_one<B: AsRef<str>>(
    reader: &mut Reader,
    allow_keep: bool,
    streaming: bool,
    callback: &impl Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
) -> io::Result<bool> {
    if !streaming {
        if let Some(head) = buffered::parse(reader.data.unread()) {
            let keep = allow_keep && head.keep;
            return match head.read(reader) {
                Ok(request) => {
                    let response = callback(request, None);
                    let keep = keep && response.status >= 200;
                    send_standard(&mut reader.stream, response, keep)?;
                    Ok(keep)
                }
                Err(e) => reject(&mut reader.stream, bad_request(e)),
            };
        }
    }
    let result = reader.receive().and_then(|(start, request, keep)| {
        reader
            .dispatch(start, request, streaming, callback)
            .map(|(reply, response)| (reply, response, keep))
    });
    match result {
        Ok((reply, response, keep)) => {
            let keep = allow_keep && keep && response.status >= 200;
            send(&mut reader.stream, reply, response, keep)?;
            Ok(keep)
        }
        Err(error) => reject(&mut reader.stream, error),
    }
}
fn reject(stream: &mut TcpStream, error: Outgoing) -> io::Result<bool> {
    let reason = if error.status == 413 {
        "Payload Too Large"
    } else {
        "Bad Request"
    };
    let response=format!("HTTP/1.1 {} {reason}\r\nConnection: close\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",error.status,error.body.len(),error.body);
    write_timed(
        stream,
        response.as_bytes(),
        Instant::now() + REQUEST_TIMEOUT,
    )?;
    Ok(false)
}

pub fn listen(host: &str, port: u16, callback: impl Fn(Incoming) -> Outgoing) -> crate::Result<()> {
    listen_with_body(host, port, false, |req, _| callback(req))
}

pub fn listen_with_body<B: AsRef<str>>(
    host: &str,
    port: u16,
    streaming: bool,
    callback: impl Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
) -> crate::Result<()> {
    workers::listen_serial(host, port, streaming, callback)
}

fn bind(host: &str, port: u16) -> crate::Result<TcpListener> {
    let host: IpAddr = host
        .parse()
        .map_err(|_| ("KHTTP2001", format!("invalid bind address '{host}'")))?;
    let listener = TcpListener::bind((host, port))
        .map_err(|e| ("KHTTP2001", format!("bind {host}:{port}: {e}")))?;
    Ok(listener)
}

fn announce(listener: &TcpListener) -> crate::Result<()> {
    eprintln!(
        "Listening on http://{}",
        listener
            .local_addr()
            .map_err(|e| ("KHTTP2001", e.to_string()))?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one_request(
        timeout: Duration,
        handler: impl Fn(Incoming) -> Outgoing + Send + 'static,
    ) -> (TcpStream, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            connection(&mut client, timeout, false, &|req, _| handler(req)).unwrap();
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        (client, server)
    }
    #[test]
    fn partial_requests_expire_and_chunked_bodies_decode() {
        let (mut stalled, thread) =
            one_request(Duration::from_millis(100), |_| panic!("handler called"));
        stalled.write_all(b"GET / HTTP/1.1\r\n").unwrap();
        let mut response = String::new();
        stalled.read_to_string(&mut response).unwrap();
        thread.join().unwrap();
        assert!(response.starts_with("HTTP/1.1 400"));
        let (mut chunked, thread) = one_request(Duration::from_secs(2), |req| {
            assert_eq!(req.body, "Kyna");
            assert_eq!(req.headers["X-Tag"], "test");
            Outgoing::text(201, "received")
        });
        chunked.write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nX-Tag: test\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nKy\r\n2\r\nna\r\n0\r\n\r\n").unwrap();
        response.clear();
        chunked.read_to_string(&mut response).unwrap();
        thread.join().unwrap();
        assert!(response.starts_with("HTTP/1.1 201"));
        assert!(response.ends_with("received"));
    }
}
