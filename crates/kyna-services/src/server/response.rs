use super::*;
pub(super) fn write_timed(
    stream: &mut TcpStream,
    mut bytes: &[u8],
    deadline: Instant,
) -> io::Result<()> {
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
pub(super) fn send_standard(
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

pub(super) fn send(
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
}
