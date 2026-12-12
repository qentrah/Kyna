//! Blocking HTTP host. Kyna callbacks run on the calling runtime thread.
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{IpAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};
use ureq::http::{header, HeaderName, HeaderValue, Request, Response};
use ureq_proto::server::{
    state::{ProvideResponse, RecvBody},
    RecvRequestResult, Reply, SendResponseResult,
};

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
    pub binary: Option<std::sync::Arc<[u8]>>,
    pub repeated_headers: Vec<(String, String)>,
}
impl Outgoing {
    pub fn text(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            body: body.into(),
            headers: Fields::new(),
            binary: None,
            repeated_headers: Vec::new(),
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
    let mut fields = Fields::new();
    for pair in req.uri().query().unwrap_or("").split_terminator('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        fields.insert(decode(key, true), decode(value, true));
    }
    Incoming {
        method: req.method().to_string(),
        path: req.uri().path().to_string(),
        query: fields,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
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

struct Reader<'a> {
    stream: &'a mut TcpStream,
    data: Vec<u8>,
    deadline: Instant,
}
impl Reader<'_> {
    fn more(&mut self) -> io::Result<()> {
        self.stream
            .set_read_timeout(Some(remaining(self.deadline)?))?;
        let mut buffer = [0; 8192];
        let n = self.stream.read(&mut buffer)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.data.extend_from_slice(&buffer[..n]);
        Ok(())
    }
    fn body(
        &mut self,
        mut recv: Reply<RecvBody>,
    ) -> Result<(Reply<ProvideResponse>, Vec<u8>), Outgoing> {
        let mut body = Vec::new();
        let mut buffer = [0; 8192];
        while !recv.is_ended() {
            let (used, n) = recv.read(&self.data, &mut buffer).map_err(bad_request)?;
            if body.len() + n > BODY_LIMIT {
                return Err(too_large());
            }
            body.extend_from_slice(&buffer[..n]);
            self.data.drain(..used);
            if used == 0 && !recv.is_ended() {
                if self.data.len() >= HEADER_LIMIT {
                    return Err(bad_request(()));
                }
                self.more().map_err(bad_request)?;
            }
        }
        Ok((recv.proceed().map_err(bad_request)?, body))
    }
    fn receive(&mut self) -> Result<(Reply<ProvideResponse>, Incoming), Outgoing> {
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
        if request
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|s| s.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .is_some_and(|n| n > BODY_LIMIT as u64)
        {
            return Err(too_large());
        }
        let (reply, body) = match recv.proceed().ok_or_else(|| bad_request(()))? {
            RecvRequestResult::ProvideResponse(reply) => (reply, Vec::new()),
            RecvRequestResult::RecvBody(body) => self.body(body)?,
            RecvRequestResult::Send100(reply) => {
                let mut buf = [0; 128];
                let (n, body) = reply.accept(&mut buf).map_err(bad_request)?;
                self.stream
                    .set_write_timeout(Some(remaining(self.deadline).map_err(bad_request)?))
                    .map_err(bad_request)?;
                self.stream.write_all(&buf[..n]).map_err(bad_request)?;
                self.body(body)?
            }
        };
        Ok((reply, incoming(request, headers, body)))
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

fn send(stream: &mut TcpStream, reply: Reply<ProvideResponse>, out: Outgoing) -> io::Result<()> {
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
    let payload = out.binary.as_deref().unwrap_or(out.body.as_bytes());
    let status = response.status().as_u16();
    response
        .headers_mut()
        .entry(header::CONTENT_TYPE)
        .or_insert(HeaderValue::from_static("text/plain; charset=utf-8"));
    response
        .headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("close"));
    if status >= 200 && status != 204 {
        response
            .headers_mut()
            .insert(header::CONTENT_LENGTH, payload.len().into());
    }
    let mut headers = reply.provide(response).map_err(http_error)?;
    let mut buffer = [0; 16384];
    while !headers.is_finished() {
        let n = headers.write(&mut buffer).map_err(http_error)?;
        if n == 0 {
            return Err(io::Error::other("response headers are too large"));
        }
        write_timed(stream, &buffer[..n], deadline)?;
    }
    if let SendResponseResult::SendBody(mut body) = headers.proceed() {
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
fn connection(
    stream: &mut TcpStream,
    timeout: Duration,
    callback: &impl Fn(Incoming) -> Outgoing,
) -> io::Result<()> {
    let mut reader = Reader {
        stream,
        data: Vec::new(),
        deadline: Instant::now() + timeout,
    };
    match reader.receive() {
        Ok((reply, request)) => send(stream, reply, callback(request)),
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
            )
        }
    }
}

pub fn listen(host: &str, port: u16, callback: impl Fn(Incoming) -> Outgoing) -> crate::Result<()> {
    let host: IpAddr = host
        .parse()
        .map_err(|_| ("KHTTP2001", format!("invalid bind address '{host}'")))?;
    let listener = TcpListener::bind((host, port))
        .map_err(|e| ("KHTTP2001", format!("bind {host}:{port}: {e}")))?;
    eprintln!(
        "Listening on http://{}",
        listener
            .local_addr()
            .map_err(|e| ("KHTTP2001", e.to_string()))?
    );
    for client in listener.incoming() {
        let mut stream = client.map_err(|e| ("KHTTP2001", format!("accept: {e}")))?;
        // Incomplete or disconnected clients do not terminate the listener.
        let _ = connection(&mut stream, REQUEST_TIMEOUT, &callback);
    }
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
            connection(&mut client, timeout, &handler).unwrap();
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
