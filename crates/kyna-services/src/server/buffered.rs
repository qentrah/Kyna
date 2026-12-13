//! Common HTTP/1.1 requests use the same httparse parser as ureq-proto,
//! without allocating a second, case-normalized header map.
use super::*;

pub(super) struct Head {
    pub method: &'static str,
    pub uri: ureq::http::Uri,
    pub keep: bool,
    headers: Fields,
    used: usize,
    length: usize,
}

// Leave the input untouched on fallback, including partial headers, streaming
// routes, ambiguous framing, expectations and unsupported request targets.
pub(super) fn parse(input: &[u8]) -> Option<Head> {
    let mut slots = [httparse::EMPTY_HEADER; 16];
    let mut req = httparse::Request::new(&mut slots);
    let httparse::Status::Complete(used) = req.parse(input).ok()? else {
        return None;
    };
    if used > HEADER_LIMIT
        || req.version != Some(1)
        || !input.starts_with(b"G") && !input.starts_with(b"P")
    {
        return None;
    }
    let method = match req.method? {
        "GET" => "GET",
        "POST" => "POST",
        _ => return None,
    };
    let path = req.path?;
    if !path.starts_with('/') {
        return None;
    }
    let uri = path.parse().ok()?;
    let mut length = None;
    let mut keep = true;
    let mut headers = Fields::new();
    for h in req.headers.iter() {
        if h.name.eq_ignore_ascii_case("transfer-encoding") || h.name.eq_ignore_ascii_case("expect")
        {
            return None;
        }
        if !h.value.is_ascii() {
            return None;
        }
        let value = std::str::from_utf8(h.value).ok()?;
        if h.name.eq_ignore_ascii_case("content-length") {
            if length.is_some() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            length = Some(value.parse::<usize>().ok()?);
        } else if h.name.eq_ignore_ascii_case("connection") {
            if value.contains('\t') {
                return None;
            }
            keep &= !value
                .split(',')
                .any(|v| v.trim().eq_ignore_ascii_case("close"));
        }
        headers.insert(h.name.to_owned(), value.trim().to_owned());
    }
    let length = match method {
        "GET" if length.unwrap_or(0) == 0 => 0,
        "POST" if length? <= BODY_LIMIT => length?,
        _ => return None,
    };
    Some(Head {
        method,
        uri,
        keep,
        headers,
        used,
        length,
    })
}

impl Head {
    pub(super) fn read(self, reader: &mut Reader) -> io::Result<Incoming> {
        let end = (self.used + self.length).min(reader.data.len());
        let mut bytes = Vec::with_capacity(self.length);
        bytes.extend_from_slice(&reader.data[self.used..end]);
        reader.data.drain(..end);
        // Read only the outstanding Content-Length directly into the body.
        // A pipelined request stays in reader.data or on the socket.
        let mut filled = bytes.len();
        bytes.resize(self.length, 0);
        while filled < self.length {
            let timeout = remaining(reader.deadline)?;
            let rest = &mut bytes[filled..];
            let n = match workers::read_ready(&reader.stream, rest) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    reader.stream.set_read_timeout(Some(timeout))?;
                    reader.stream.read(rest)?
                }
                result => result?,
            };
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            filled += n;
        }
        Ok(make_request(self.method, &self.uri, self.headers, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_requests_match_the_protocol_reader() {
        for input in [
            "GET /items?tag=a+b&x=%2B HTTP/1.1\r\nHost: localhost\r\nX-One: a\r\nX-One: b\r\n\r\n",
            "POST /data HTTP/1.1\r\nHost: example\r\nContent-Length: 4\r\nConnection: keep-alive, Close\r\n\r\nKyπ",
            "POST / HTTP/1.1\r\nContent-length: 0\r\n\r\n",
        ] {
            let listener = TcpListener::bind(("127.0.0.1",0)).unwrap();
            let mut peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (stream,_) = listener.accept().unwrap();
            let mut reader = Reader {
                stream,
                data: [input.as_bytes(), b"GET /next"].concat(),
                deadline: Instant::now()+REQUEST_TIMEOUT,
            };
            let head = parse(&reader.data).unwrap();
            let keep = head.keep;
            let actual = head.read(&mut reader).unwrap();
            assert_eq!(reader.data,b"GET /next");
            // A partial header on entry forces the normal protocol state machine.
            reader.data = input.as_bytes()[..3].to_vec();
            peer.write_all(&input.as_bytes()[3..]).unwrap();
            let (reply, expected, normal_keep) = reader.receive(&|_,_|false, &|req|Outgoing::new(200,req)).map_err(|_|()).unwrap();
            assert!(reply.is_some());
            assert_eq!(keep,normal_keep);
            assert_eq!(actual.method,expected.body.method);
            assert_eq!(actual.path,expected.body.path);
            assert_eq!(actual.query,expected.body.query);
            assert_eq!(actual.headers,expected.body.headers);
            assert_eq!(actual.body,expected.body.body);
        }
    }

    #[test]
    fn special_or_ambiguous_requests_require_protocol_validation() {
        for fields in [
            "Content-Length: 1\r\ncontent-Length: 1",
            "Content-Length: 1\r\nTransfer-Encoding: chunked",
            "Transfer-Encoding: chunked",
            "Content-Length: 1048577",
            "Content-Length: 12x",
            "Expect: 100-continue\r\nContent-Length: 5",
            "Host: localhost",
        ] {
            let input = format!("POST / HTTP/1.1\r\n{fields}\r\n\r\n");
            assert!(parse(input.as_bytes()).is_none(), "{fields}");
        }
        for input in [
            "GET / HTTP/1.1\r\nContent-Length: 1\r\n\r\n",
            "GET / HTTP/1.0\r\n\r\n",
            "GET / HTTP/1.1\r\n",
            "HEAD / HTTP/1.1\r\n\r\n",
        ] {
            assert!(parse(input.as_bytes()).is_none());
        }
    }
}
