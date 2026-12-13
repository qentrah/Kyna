//! Each HTTP worker owns its Kyna callbacks and multiplexes idle connections.
mod buffered;
mod checksum;
mod workers;
use std::{
    collections::BTreeMap,
    io::{self, IoSlice, IsTerminal, Read, Write},
    net::{IpAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};
use ureq::http::{header, HeaderName, HeaderValue, Request, Response};
use ureq_proto::server::{
    state::{ProvideResponse, RecvBody},
    RecvRequestResult, Reply, SendResponseResult,
};
pub use workers::listen_with_workers;

pub type Fields = BTreeMap<String, String>;
const BODY_LIMIT: usize = 1024 * 1024;

pub struct Incoming {
    pub method: String,
    pub path: String,
    pub query: Fields,
    pub headers: Fields,
    pub body: String,
    pub stream: Option<BodyStream>,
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

fn incoming(req: Request<()>, headers: Fields, body: Vec<u8>) -> Incoming {
    make_request(req.method().as_str(), req.uri(), headers, body)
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
        stream: None,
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

type Received<B> = (Option<Reply<ProvideResponse>>, Outgoing<B>, bool);

struct Reader {
    stream: TcpStream,
    data: Vec<u8>,
    deadline: Instant,
}
impl Reader {
    fn more(&mut self) -> io::Result<()> {
        self.read_more(8192)
    }
    fn read_more(&mut self, size: usize) -> io::Result<()> {
        let timeout = remaining(self.deadline)?;
        #[cfg(unix)]
        if size > HEADER_LIMIT && self.data.is_empty() && self.data.capacity() <= 65536 {
            // Read into spare capacity without clearing a large scratch buffer
            // on every partial read. The parser retains any pipelined bytes.
            use rustix::{
                buffer::spare_capacity,
                net::{recv, RecvFlags},
            };
            self.data.reserve_exact(65536);
            let n = match recv(
                &self.stream,
                spare_capacity(&mut self.data),
                RecvFlags::DONTWAIT,
            ) {
                Ok((_, n)) => n,
                Err(rustix::io::Errno::AGAIN) => {
                    self.stream.set_read_timeout(Some(timeout))?;
                    recv(
                        &self.stream,
                        spare_capacity(&mut self.data),
                        RecvFlags::empty(),
                    )?
                    .1
                }
                Err(e) => return Err(e.into()),
            };
            return if n == 0 {
                Err(io::ErrorKind::UnexpectedEof.into())
            } else {
                Ok(())
            };
        }
        let start = self.data.len();
        self.data.resize(start + size, 0);
        let buffer = &mut self.data[start..];
        #[cfg(unix)]
        let ready = match workers::read_ready(&self.stream, buffer) {
            Ok(n) => Some(n),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
            Err(e) => return Err(e),
        };
        #[cfg(not(unix))]
        let ready = None;
        let n = match ready {
            Some(n) => n,
            None => {
                self.stream.set_read_timeout(Some(timeout))?;
                self.stream.read(buffer)?
            }
        };
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.data.truncate(start + n);
        Ok(())
    }
    fn chunk(
        &mut self,
        recv: &mut Reply<RecvBody>,
        total: &mut usize,
        buffer: &mut [u8],
    ) -> Result<usize, Outgoing> {
        while !recv.is_ended() {
            let (used, n) = recv.read(&self.data, buffer).map_err(bad_request)?;
            *total += n;
            if *total > BODY_LIMIT {
                return Err(too_large());
            }
            self.data.drain(..used);
            if n > 0 {
                return Ok(n);
            }
            if used == 0 && !recv.is_ended() {
                if self.data.len() >= HEADER_LIMIT {
                    return Err(bad_request(()));
                }
                self.more().map_err(bad_request)?;
            }
        }
        Ok(0)
    }

    fn receive<B>(
        &mut self,
        streaming: &impl Fn(&str, &str) -> bool,
        callback: &impl Fn(Incoming) -> Outgoing<B>,
    ) -> Result<Received<B>, Outgoing> {
        let mut streaming_route = None;
        if let Some(head) = buffered::parse(&self.data) {
            if !streaming(head.method, head.uri.path()) {
                let keep = head.keep;
                let req = head.read(self).map_err(bad_request)?;
                return Ok((None, callback(req), keep));
            }
            streaming_route = Some(true);
        }
        let mut recv = Reply::new().map_err(bad_request)?;
        let (request, headers) = loop {
            let (used, req) = recv.try_request(&self.data).map_err(bad_request)?;
            if let Some(req) = req {
                if used > HEADER_LIMIT {
                    return Err(bad_request(()));
                }
                // Preserve the header spelling used by Kyna object member lookups.
                // The HTTP parser has already validated this exact header section.
                let lines = String::from_utf8_lossy(&self.data[..used]);
                let headers = lines
                    .lines()
                    .skip(1)
                    .filter_map(|line| line.split_once(':'))
                    .map(|(k, v)| (k.to_owned(), v.trim().to_owned()))
                    .collect();
                self.data.drain(..used);
                break (req, headers);
            }
            if self.data.len() >= HEADER_LIMIT {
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
        let stream = streaming_route
            .unwrap_or_else(|| streaming(request.method().as_str(), request.uri().path()));
        let mut body = match recv.proceed().ok_or_else(|| bad_request(()))? {
            RecvRequestResult::ProvideResponse(reply) => {
                if length.unwrap_or(0) != 0 || transfer.is_some() {
                    return Err(bad_request(()));
                }
                let mut req = incoming(request, headers, Vec::new());
                if stream {
                    req.stream = Some(BodyStream::default());
                }
                return Ok((Some(reply), callback(req), keep));
            }
            RecvRequestResult::RecvBody(body) => body,
            RecvRequestResult::Send100(reply) => {
                let mut buf = [0; 128];
                let (n, body) = reply.accept(&mut buf).map_err(bad_request)?;
                write_timed(&mut self.stream, &buf[..n], self.deadline).map_err(bad_request)?;
                body
            }
        };
        if stream {
            let upload = BodyStream::default();
            *upload.0.borrow_mut() = Some(Upload {
                reader: Reader {
                    stream: self.stream.try_clone().map_err(bad_request)?,
                    data: std::mem::take(&mut self.data),
                    deadline: self.deadline,
                },
                body,
                total: 0,
                failure: None,
            });
            let mut req = incoming(request, headers, Vec::new());
            req.stream = Some(upload.clone());
            let response = callback(req);
            // Invalidate any reader retained by user code before the next request.
            let mut state = upload.0.borrow_mut().take().unwrap();
            if let Some(error) = state.failure {
                return Err(error);
            }
            self.data = state.reader.data;
            body = state.body;
            let mut discard = [0; 8192];
            while self.chunk(&mut body, &mut state.total, &mut discard)? > 0 {}
            return Ok((Some(body.proceed().map_err(bad_request)?), response, keep));
        }
        let mut total = 0;
        let mut bytes = Vec::new();
        if let Some(length) = length {
            // Decode directly into the final allocation. Only enlarge reads
            // for validated fixed-size bodies, leaving chunk framing bounded.
            bytes.resize(length as usize, 0);
            while !body.is_ended() {
                let rest = &mut bytes[total..];
                if rest.is_empty() {
                    return Err(bad_request(()));
                }
                if self.data.is_empty() {
                    self.read_more(rest.len().min(65536)).map_err(bad_request)?;
                }
                self.chunk(&mut body, &mut total, rest)?;
            }
            if total != bytes.len() {
                return Err(bad_request(()));
            }
        } else {
            let mut buffer = [0; 8192];
            loop {
                let n = self.chunk(&mut body, &mut total, &mut buffer)?;
                if n == 0 {
                    break;
                }
                bytes.extend_from_slice(&buffer[..n]);
            }
        }
        Ok((
            Some(body.proceed().map_err(bad_request)?),
            callback(incoming(request, headers, bytes)),
            keep,
        ))
    }
}

struct Upload {
    reader: Reader,
    body: Reply<RecvBody>,
    total: usize,
    failure: Option<Outgoing>,
}

#[derive(Clone, Default)]
pub struct BodyStream(std::rc::Rc<std::cell::RefCell<Option<Upload>>>);

impl BodyStream {
    pub fn read_chunk(&self) -> crate::Result<Vec<u8>> {
        let mut buffer = [0; 8192];
        let n = self.read_into(&mut buffer)?;
        Ok(buffer[..n].to_vec())
    }

    /// Consume the remaining bytes without materializing a Kyna array per chunk.
    pub fn read_summary(&self) -> crate::Result<(usize, u64)> {
        let mut buffer = [0; 8192];
        let mut bytes = 0;
        let mut checksum = 0;
        loop {
            let n = self.read_into(&mut buffer)?;
            if n == 0 {
                return Ok((bytes, checksum));
            }
            bytes += n;
            checksum += checksum::sum(&buffer[..n]);
        }
    }

    fn read_into(&self, buffer: &mut [u8]) -> crate::Result<usize> {
        let mut slot = self.0.borrow_mut();
        let Some(state) = slot.as_mut() else {
            return Ok(0);
        };
        if state.failure.is_none() {
            match state
                .reader
                .chunk(&mut state.body, &mut state.total, buffer)
            {
                Ok(n) => return Ok(n),
                Err(error) => state.failure = Some(error),
            }
        }
        Err(("KHTTP2002", state.failure.as_ref().unwrap().body.clone()))
    }
}

fn bad_request<T>(_: T) -> Outgoing {
    Outgoing::text(400, "invalid HTTP request")
}
fn too_large() -> Outgoing {
    Outgoing::text(413, "request body is too large")
}

fn write_timed(stream: &mut TcpStream, mut bytes: &[u8], deadline: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        stream.set_write_timeout(Some(remaining(deadline)?))?;
        let n = stream.write(bytes)?;
        if n == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        bytes = &bytes[n..];
    }
    Ok(())
}
fn http_error(e: ureq_proto::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

fn write_fixed(
    stream: &mut TcpStream,
    headers: &[u8],
    payload: &[u8],
    deadline: Instant,
) -> io::Result<()> {
    let mut parts = [IoSlice::new(headers), IoSlice::new(payload)];
    let mut pending = if payload.is_empty() {
        &mut parts[..1]
    } else {
        &mut parts[..]
    };
    // Try the common writable case without a setsockopt per response.
    // Partial writes and backpressure retain the original blocking deadline.
    #[cfg(any(target_vendor = "apple", target_os = "linux"))]
    {
        use rustix::net::{sendmsg, SendAncillaryBuffer, SendFlags};
        let flags = SendFlags::DONTWAIT;
        #[cfg(target_os = "linux")]
        let flags = flags | SendFlags::NOSIGNAL;
        match sendmsg(
            &*stream,
            pending,
            &mut SendAncillaryBuffer::default(),
            flags,
        ) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(sent) => IoSlice::advance_slices(&mut pending, sent),
            Err(rustix::io::Errno::AGAIN) => (),
            Err(e) => return Err(e.into()),
        }
    }
    while !pending.is_empty() {
        stream.set_write_timeout(Some(remaining(deadline)?))?;
        let sent = stream.write_vectored(pending)?;
        if sent == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        IoSlice::advance_slices(&mut pending, sent);
    }
    Ok(())
}

// Only the byte count varies in a plain 200 response. No application-supplied
// header names or values enter this encoder.
fn send_standard(
    stream: &mut TcpStream,
    response: Outgoing<impl AsRef<str>>,
    keep: bool,
) -> io::Result<()> {
    if response.status != 200
        || !response.headers.is_empty()
        || !response.repeated_headers.is_empty()
        || response.binary.is_some()
    {
        // The fast parser only accepts completed HTTP/1.1 GET and POST requests.
        // Both use the same response framing, including the rules for 204 and 304.
        let mut request = Reply::new().map_err(http_error)?;
        request
            .try_request(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .map_err(http_error)?;
        let Some(RecvRequestResult::ProvideResponse(reply)) = request.proceed() else {
            return Err(io::Error::other("cannot initialize response encoder"));
        };
        return send(stream, reply, response, keep);
    }
    let payload = response.body.as_ref().as_bytes();
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let mut headers = [0; 128];
    let mut cursor = &mut headers[..];
    cursor.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/plain; charset=utf-8\r\n")?;
    if !keep {
        cursor.write_all(b"connection: close\r\n")?;
    }
    write!(cursor, "content-length: {}\r\n\r\n", payload.len())?;
    let unused = cursor.len();
    write_fixed(
        stream,
        &headers[..headers.len() - unused],
        payload,
        deadline,
    )
}

fn send(
    stream: &mut TcpStream,
    reply: Reply<ProvideResponse>,
    out: Outgoing<impl AsRef<str>>,
    keep: bool,
) -> io::Result<()> {
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let mut response = Response::new(());
    *response.status_mut() =
        ureq::http::StatusCode::from_u16(out.status).map_err(io::Error::other)?;
    for (key, value) in out.headers.into_iter().chain(out.repeated_headers) {
        if let (Ok(key), Ok(value)) = (HeaderName::try_from(key), HeaderValue::try_from(value)) {
            if key != header::TRANSFER_ENCODING
                && key != header::CONTENT_LENGTH
                && key != header::CONNECTION
            {
                response.headers_mut().append(key, value);
            }
        }
    }
    let payload = out
        .binary
        .as_deref()
        .unwrap_or_else(|| out.body.as_ref().as_bytes());
    let status = response.status().as_u16();
    response
        .headers_mut()
        .entry(header::CONTENT_TYPE)
        .or_insert(HeaderValue::from_static("text/plain; charset=utf-8"));
    if !keep {
        response
            .headers_mut()
            .insert(header::CONNECTION, HeaderValue::from_static("close"));
    }
    if status >= 200 && status != 204 {
        response
            .headers_mut()
            .insert(header::CONTENT_LENGTH, payload.len().into());
    }
    let mut headers = reply.provide(response).map_err(http_error)?;
    let mut buffer = [0; 16384];
    let mut pending = 0;
    while !headers.is_finished() {
        let n = headers.write(&mut buffer).map_err(http_error)?;
        if n == 0 {
            return Err(io::Error::other("response headers are too large"));
        }
        if headers.is_finished() {
            pending = n;
        } else {
            write_timed(stream, &buffer[..n], deadline)?;
        }
    }
    let next = headers.proceed();
    // Send the final header block and fixed-length payload in one system call
    // when possible. The protocol state decides whether a body is allowed.
    if let SendResponseResult::SendBody(body) = &next {
        if !body.is_chunked() && !body.is_finished() {
            return write_fixed(stream, &buffer[..pending], payload, deadline);
        }
    }
    write_timed(stream, &buffer[..pending], deadline)?;
    if let SendResponseResult::SendBody(mut body) = next {
        let mut input = payload;
        while !body.is_finished() {
            let (used, n) = body.write(input, &mut buffer).map_err(http_error)?;
            if used == 0 && n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            input = &input[used..];
            write_timed(stream, &buffer[..n], deadline)?;
        }
    }
    Ok(())
}
fn serve_one<B: AsRef<str>>(
    reader: &mut Reader,
    allow_keep: bool,
    streaming: &impl Fn(&str, &str) -> bool,
    callback: &impl Fn(Incoming) -> Outgoing<B>,
) -> io::Result<bool> {
    let result = reader.receive(streaming, callback);
    let stream = &mut reader.stream;
    match result {
        Ok((reply, response, keep)) => {
            let keep = allow_keep && keep && response.status >= 200;
            match reply {
                Some(reply) => send(stream, reply, response, keep)?,
                None => send_standard(stream, response, keep)?,
            }
            Ok(keep)
        }
        Err(error) => {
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
    }
}

pub fn listen(host: &str, port: u16, callback: impl Fn(Incoming) -> Outgoing) -> crate::Result<()> {
    listen_with_workers(host, port, 1, None, |_, _| false, callback)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn standard_response(response: Outgoing, keep: bool) -> String {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        send_standard(&mut stream, response, keep).unwrap();
        drop(stream);
        let mut wire = String::new();
        client.read_to_string(&mut wire).unwrap();
        wire
    }

    #[test]
    fn plain_response_counts_utf8_bytes_and_honors_connection_policy() {
        let wire = standard_response(Outgoing::text(200, "π"), true);
        assert_eq!(
            wire,
            "HTTP/1.1 200 OK\r\ncontent-type: text/plain; charset=utf-8\r\ncontent-length: 2\r\n\r\nπ"
        );
        let empty = standard_response(Outgoing::text(200, ""), false);
        assert!(empty.ends_with("connection: close\r\ncontent-length: 0\r\n\r\n"));
    }

    #[test]
    fn standard_response_validates_headers_and_suppresses_forbidden_bodies() {
        let mut response = Outgoing::text(200, "ok");
        response
            .headers
            .insert("Content-Length".into(), "99".into());
        response.headers.insert("Connection".into(), "close".into());
        response.headers.insert("X-Bad".into(), "a\r\nb".into());
        response.repeated_headers = vec![
            ("Set-Cookie".into(), "first=1".into()),
            ("Set-Cookie".into(), "second=2".into()),
        ];
        let wire = standard_response(response, true);
        assert!(!wire.contains("connection:"));
        assert!(!wire.contains("x-bad:"));
        assert_eq!(wire.matches("content-length:").count(), 1);
        assert!(wire.contains("content-length: 2\r\n"));
        assert!(wire.contains("set-cookie: first=1\r\nset-cookie: second=2\r\n"));
        for status in [204, 304] {
            let wire = standard_response(Outgoing::text(status, "hidden"), true);
            assert!(wire.starts_with(&format!("HTTP/1.1 {status} ")));
            assert!(wire.ends_with("\r\n\r\n"));
        }
    }

    fn one_request(
        timeout: Duration,
        handler: impl Fn(Incoming) -> Outgoing + Send + 'static,
    ) -> (TcpStream, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = Reader {
                stream,
                data: Vec::new(),
                deadline: Instant::now() + timeout,
            };
            serve_one(&mut reader, false, &|_, path| path == "/stream", &handler).unwrap();
        });
        let client = TcpStream::connect(addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        (client, server)
    }
    #[test]
    fn streaming_disconnect_timeout_and_limit_override_handler_success() {
        for mode in ["disconnect", "timeout", "limit"] {
            let (mut client, server) = one_request(Duration::from_millis(500), |req| {
                let stream = req.stream.unwrap();
                while let Ok(bytes) = stream.read_chunk() {
                    assert!(!bytes.is_empty(), "expected an upload failure");
                }
                Outgoing::text(200, "unreachable")
            });
            client.write_all(b"POST /stream HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
            match mode {
                "disconnect" => client.shutdown(std::net::Shutdown::Write).unwrap(),
                "limit" => {
                    write!(client, "{:x}\r\n", BODY_LIMIT + 1).unwrap();
                    client.write_all(&vec![b'x'; BODY_LIMIT + 1]).unwrap();
                }
                _ => {}
            }
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            server.join().unwrap();
            let expected = if mode == "limit" { 413 } else { 400 };
            assert!(
                response.starts_with(&format!("HTTP/1.1 {expected}")),
                "{response}"
            );
        }
    }

    #[test]
    fn fixed_length_responses_preserve_binary_data_and_suppress_head_bodies() {
        for method in ["GET", "HEAD"] {
            let (mut client, thread) = one_request(Duration::from_secs(2), |_| {
                let mut response = Outgoing::text(200, "");
                response.binary = Some(vec![0xff; 65536].into());
                response
            });
            write!(client, "{method} / HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut response = Vec::new();
            client.read_to_end(&mut response).unwrap();
            thread.join().unwrap();
            let end = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = std::str::from_utf8(&response[..end]).unwrap();
            assert!(headers.to_lowercase().contains("content-length: 65536"));
            if method == "HEAD" {
                assert_eq!(response.len(), end);
            } else {
                assert_eq!(&response[end..], vec![0xff; 65536]);
            }
        }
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
