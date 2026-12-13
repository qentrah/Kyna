//! Poll parked sockets and drain readable edges without blocking on silent peers.
use super::super::Pending;
use super::*;
use mio::Events;
use std::collections::BTreeMap;
#[cfg(not(unix))]
use std::io::Read;

pub(super) fn serve<B: AsRef<str>>(
    mut poll: Poll,
    source: Source<'_>,
    streaming: bool,
    handler: &impl Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
) -> io::Result<()> {
    let mut events = Events::with_capacity(128);
    let mut idle = BTreeMap::<Token, (Parked, Instant)>::new();
    let mut token = 0usize;
    let mut sweep = Instant::now() + IDLE_TIMEOUT;
    let mut buffer = Pending::default();
    loop {
        let mut accepted = if idle.len() == IDLE_LIMIT {
            None
        } else {
            match source.next(idle.is_empty())? {
                Ok(job) => Some(job),
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                Err(mpsc::TryRecvError::Empty) => None,
            }
        };
        events.clear();
        if accepted.is_none() && idle.is_empty() && matches!(source, Source::Queue { .. }) {
            // The only possible event is a handoff. An early unpark leaves
            // a token, and the queue check below handles spurious wakeups.
            std::thread::park();
        } else if accepted.is_none() || !idle.is_empty() {
            let timeout = if accepted.is_some() {
                Some(Duration::ZERO)
            } else if idle.is_empty() {
                None
            } else {
                Some(sweep.saturating_duration_since(Instant::now()))
            };
            // Windows emulates edge-triggered accepts. Recheck the serial
            // listener even if a peer disconnect races its next notification.
            #[cfg(windows)]
            let timeout = if matches!(source, Source::Listener(_)) && idle.len() < IDLE_LIMIT {
                Some(
                    timeout
                        .unwrap_or(Duration::MAX)
                        .min(Duration::from_millis(50)),
                )
            } else {
                timeout
            };
            if let Err(e) = poll.poll(&mut events, timeout) {
                if e.kind() != io::ErrorKind::Interrupted {
                    return Err(e);
                }
                events.clear();
            }
        }
        if let Source::Queue { worker, queue } = &source {
            // A handoff can race an existing connection becoming readable.
            // Withdraw first, then claim before entering a blocking handler.
            if accepted.is_none() && idle.len() < IDLE_LIMIT {
                worker.available.store(BUSY, Ordering::SeqCst);
                match queue.claim() {
                    Ok(job) => accepted = Some(job),
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        }
        let now = Instant::now();
        if now >= sweep {
            idle.retain(|_, (_, deadline)| *deadline > now);
            sweep = now + Duration::from_secs(1);
        }
        let new_connection = accepted.map(|job| {
            token = token.wrapping_add(1).max(1);
            (Token(token), Some(job))
        });
        let ready = events.iter().map(|event| (event.token(), None));
        for (key, accepted) in new_connection.into_iter().chain(ready) {
            let is_new = accepted.is_some();
            let (stream, started) = match accepted {
                Some(job) => job,
                None => {
                    let Some((socket, _)) = idle.remove(&key) else {
                        continue;
                    };
                    let Ok(stream) = resume(socket, &poll) else {
                        continue;
                    };
                    (stream, Instant::now())
                }
            };
            if let Some((stream, expires)) =
                handle(stream, started, &mut buffer, streaming, handler)
            {
                if let Ok(socket) = park(stream, key, &poll, is_new) {
                    idle.insert(key, (socket, expires));
                }
            }
        }
    }
}

fn handle<B: AsRef<str>>(
    stream: TcpStream,
    started: Instant,
    buffer: &mut Pending,
    streaming: bool,
    callback: &impl Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
) -> Option<(TcpStream, Instant)> {
    let mut last_active = started;
    let mut reader = Reader {
        stream,
        data: std::mem::take(buffer),
        deadline: last_active + REQUEST_TIMEOUT,
    };
    // Drain a readable edge, including pipelined requests. Silent peers stay
    // parked. Partial requests use the normal deadline-aware blocking reader.
    let keep = loop {
        if reader.data.unread().is_empty() {
            match read_initial(&reader.stream, reader.data.reset()) {
                Ok(0) => break false,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => break e.kind() == io::ErrorKind::WouldBlock,
            }
        }
        if !matches!(serve_one(&mut reader, true, streaming, callback), Ok(true)) {
            break false;
        }
        last_active = Instant::now();
        reader.deadline = last_active + REQUEST_TIMEOUT;
    };
    reader.data.reset();
    *buffer = reader.data;
    keep.then_some((reader.stream, last_active + IDLE_TIMEOUT))
}

fn read_initial(stream: &TcpStream, data: &mut Vec<u8>) -> io::Result<usize> {
    #[cfg(unix)]
    if data.capacity() <= HEADER_LIMIT {
        use rustix::{
            buffer::spare_capacity,
            net::{recv, RecvFlags},
        };
        data.reserve_exact(HEADER_LIMIT);
        return Ok(recv(stream, spare_capacity(data), RecvFlags::DONTWAIT)?.1);
    }
    // A previous upload may have enlarged the reusable worker buffer. Limit
    // this read to the header window without copying through a stack buffer.
    data.resize(HEADER_LIMIT, 0);
    let result = read_ready(stream, data);
    data.truncate(result.as_ref().copied().unwrap_or(0));
    result
}

// Unix readiness registration is tied to the open file descriptor. Keep it
// registered until close and use a per-read flag to preserve blocking deadlines.
#[cfg(unix)]
type Parked = TcpStream;

#[cfg(unix)]
pub(in super::super) fn read_ready(stream: &TcpStream, data: &mut [u8]) -> io::Result<usize> {
    use rustix::net::{recv, RecvFlags};
    Ok(recv(stream, data, RecvFlags::DONTWAIT)?.1)
}

#[cfg(unix)]
fn park(stream: TcpStream, key: Token, poll: &Poll, is_new: bool) -> io::Result<Parked> {
    use std::os::fd::AsRawFd;
    if is_new {
        let mut source = mio::unix::SourceFd(&stream.as_raw_fd());
        poll.registry()
            .register(&mut source, key, Interest::READABLE)?;
    }
    Ok(stream)
}

#[cfg(unix)]
fn resume(socket: Parked, _: &Poll) -> io::Result<TcpStream> {
    Ok(socket)
}

#[cfg(not(unix))]
type Parked = mio::net::TcpStream;

#[cfg(not(unix))]
pub(in super::super) fn read_ready(mut stream: &TcpStream, data: &mut [u8]) -> io::Result<usize> {
    stream.set_nonblocking(true)?;
    let result = stream.read(data);
    stream.set_nonblocking(false)?;
    result
}

#[cfg(not(unix))]
fn park(stream: TcpStream, key: Token, poll: &Poll, _: bool) -> io::Result<Parked> {
    stream.set_nonblocking(true)?;
    let mut socket = mio::net::TcpStream::from_std(stream);
    poll.registry()
        .register(&mut socket, key, Interest::READABLE)?;
    Ok(socket)
}

#[cfg(not(unix))]
fn resume(mut socket: Parked, poll: &Poll) -> io::Result<TcpStream> {
    poll.registry().deregister(&mut socket)?;
    let stream: TcpStream = socket.into();
    stream.set_nonblocking(false)?;
    Ok(stream)
}
