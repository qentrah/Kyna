use super::*;
use std::{cell::RefCell, rc::Rc};

pub(super) enum Start {
    Empty(Reply<ProvideResponse>),
    Body(Reply<RecvBody>),
}

// Both modes use the same decoder, deadline and cumulative byte limit.
impl Reader {
    fn chunk(
        &mut self,
        recv: &mut Reply<RecvBody>,
        total: &mut usize,
        buf: &mut [u8],
    ) -> Result<usize, Outgoing> {
        while !recv.is_ended() {
            let (used, n) = recv.read(self.data.unread(), buf).map_err(bad_request)?;
            *total += n;
            if *total > BODY_LIMIT {
                return Err(too_large());
            }
            self.data.consume(used);
            if n > 0 {
                return Ok(n);
            }
            if used == 0 && !recv.is_ended() {
                if self.data.unread().len() >= HEADER_LIMIT {
                    return Err(bad_request(()));
                }
                self.more().map_err(bad_request)?;
            }
        }
        Ok(0)
    }

    pub(super) fn dispatch<B>(
        &mut self,
        start: Start,
        mut request: Incoming,
        streaming: bool,
        callback: &impl Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
    ) -> Result<(Reply<ProvideResponse>, Outgoing<B>), Outgoing> {
        if streaming {
            let state = State {
                start,
                reader: Reader {
                    stream: self.stream.try_clone().map_err(bad_request)?,
                    data: std::mem::take(&mut self.data),
                    deadline: self.deadline,
                },
                total: 0,
                error: None,
            };
            let active = Active {
                reader: BodyStream(Rc::new(RefCell::new(Some(state)))),
            };
            let response = callback(request, Some(active.reader.clone()));
            let mut state = active.reader.0.borrow_mut().take().unwrap();
            // A handler can return early. Consume and validate the remaining
            // body before sending success, unless it explicitly cancelled.
            while state.read(&mut [0; 8192])? != 0 {}
            self.data = state.reader.data;
            return Ok((state.start.finish()?, response));
        }
        if let Start::Body(mut recv) = start {
            let mut bytes = Vec::new();
            let mut buf = [0; 8192];
            let mut total = 0;
            loop {
                let n = self.chunk(&mut recv, &mut total, &mut buf)?;
                if n == 0 {
                    break;
                }
                bytes.extend_from_slice(&buf[..n]);
            }
            request.body = String::from_utf8(bytes)
                .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
            Ok((
                recv.proceed().map_err(bad_request)?,
                callback(request, None),
            ))
        } else {
            Ok((start.finish()?, callback(request, None)))
        }
    }
}

impl Start {
    fn finish(self) -> Result<Reply<ProvideResponse>, Outgoing> {
        match self {
            Self::Empty(reply) => Ok(reply),
            Self::Body(recv) => recv.proceed().map_err(bad_request),
        }
    }
}

struct State {
    start: Start,
    reader: Reader,
    total: usize,
    error: Option<Outgoing>,
}
impl State {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Outgoing> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        let Start::Body(recv) = &mut self.start else {
            return Ok(0);
        };
        self.reader.chunk(recv, &mut self.total, buf)
    }
}

/// Copies share a cursor and become invalid when the callback exits.
#[derive(Clone)]
pub struct BodyStream(Rc<RefCell<Option<State>>>);
struct Active {
    reader: BodyStream,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.reader.0.borrow_mut().take();
    }
}
impl BodyStream {
    pub fn read(&self, limit: usize) -> crate::Result<Vec<u8>> {
        if !(1..=8192).contains(&limit) {
            return Err(("KHTTP1106", "read size must be 1 through 8192".into()));
        }
        let mut active = self.0.borrow_mut();
        let state = active
            .as_mut()
            .ok_or_else(|| ("KHTTP1107", "request reader has expired".into()))?;
        let mut bytes = vec![0; limit];
        match state.read(&mut bytes) {
            Ok(n) => {
                bytes.truncate(n);
                Ok(bytes)
            }
            Err(error) => {
                let message = error.body.clone();
                state.error = Some(error);
                Err(("KHTTP1108", message))
            }
        }
    }

    /// Count and sum remaining unsigned bytes without creating per-byte values.
    pub fn read_summary(&self) -> crate::Result<(usize, u64)> {
        let mut active = self.0.borrow_mut();
        let state = active
            .as_mut()
            .ok_or_else(|| ("KHTTP1107", "request reader has expired".into()))?;
        let mut buf = [0; 8192];
        let (mut count, mut sum) = (0, 0);
        loop {
            match state.read(&mut buf) {
                Ok(0) => return Ok((count, sum)),
                Ok(n) => {
                    count += n;
                    sum += checksum::sum(&buf[..n]);
                }
                Err(error) => {
                    let message = error.body.clone();
                    state.error = Some(error);
                    return Err(("KHTTP1108", message));
                }
            }
        }
    }

    pub fn cancel(&self) {
        if let Some(state) = self.0.borrow_mut().as_mut() {
            state
                .error
                .get_or_insert_with(|| Outgoing::text(400, "request body cancelled"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serve(
        timeout: Duration,
        handler: impl Fn(BodyStream) + Send + 'static,
    ) -> (TcpStream, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let thread = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let retained = RefCell::new(None);
            connection(&mut socket, timeout, true, &|_, reader| {
                let reader = reader.unwrap();
                *retained.borrow_mut() = Some(reader.clone());
                handler(reader);
                Outgoing::text(200, "ok")
            })
            .unwrap();
            if let Some(reader) = retained.into_inner() {
                assert_eq!(reader.read(1).unwrap_err().0, "KHTTP1107");
            }
        });
        (client, thread)
    }

    fn status(mut client: TcpStream, thread: std::thread::JoinHandle<()>, expected: u16) {
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        thread.join().unwrap();
        assert!(
            response.starts_with(&format!("HTTP/1.1 {expected} ")),
            "{response}"
        );
    }

    #[test]
    fn reads_share_position_and_expire_after_response() {
        let (mut client, thread) = serve(Duration::from_secs(3), |reader| {
            assert!(reader.read(0).is_err());
            assert!(reader.read(8193).is_err());
            assert_eq!(reader.read(1).unwrap(), [255]);
            assert_eq!(reader.clone().read(1).unwrap(), [0]);
            assert_eq!(reader.read(1).unwrap(), [42]);
            assert!(reader.read(1).unwrap().is_empty());
            assert!(reader.read(1).unwrap().is_empty());
        });
        client
            .write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 3\r\n\r\n\xff\x00*")
            .unwrap();
        status(client, thread, 200);
    }

    #[test]
    fn incomplete_bodies_fail_even_when_the_handler_catches_the_error() {
        for disconnect in [true, false] {
            let (mut client, thread) = serve(Duration::from_millis(300), |reader| {
                assert_eq!(reader.read(1).unwrap_err().0, "KHTTP1108");
            });
            client
                .write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 1\r\n\r\n")
                .unwrap();
            if disconnect {
                client.shutdown(std::net::Shutdown::Write).unwrap();
            }
            status(client, thread, 400);
        }
    }

    #[test]
    fn declared_and_chunked_limits_apply_even_when_handler_returns_early() {
        let (mut client, thread) = serve(Duration::from_secs(3), |_| {
            panic!("dispatched oversized request")
        });
        client
            .write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 1048577\r\n\r\n")
            .unwrap();
        status(client, thread, 413);
        let (mut client, thread) = serve(Duration::from_secs(3), |reader| {
            assert_eq!(reader.read(1).unwrap(), [65])
        });
        client.write_all(b"POST / HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nA\r\n100000\r\n").unwrap();
        client.write_all(&vec![0; BODY_LIMIT]).unwrap();
        status(client, thread, 413);
    }
}
