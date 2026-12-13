use super::*;
use mio::{Events, Interest, Poll, Token};
use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
    sync::{Arc, Condvar, Mutex, OnceLock},
};

thread_local! {
    static WORKER_POOL: RefCell<Option<(Arc<Pool>, usize)>> = const { RefCell::new(None) };
}

fn bind(host: &str, port: u16) -> crate::Result<TcpListener> {
    let host: IpAddr = host
        .parse()
        .map_err(|_| ("KHTTP2001", format!("invalid bind address '{host}'")))?;
    let listener = TcpListener::bind((host, port))
        .map_err(|e| ("KHTTP2001", format!("bind {host}:{port}: {e}")))?;
    if io::stderr().is_terminal()
        && std::env::var_os("KYNA_QUIET").is_none()
        && std::env::var_os("KYNA_DIAGNOSTIC_FORMAT").is_none()
    {
        let address = listener
            .local_addr()
            .map_err(|e| ("KHTTP2001", e.to_string()))?;
        let color = match std::env::var("KYNA_COLOR").as_deref() {
            Ok("always") => true,
            Ok("never") => false,
            _ => {
                std::env::var_os("NO_COLOR").is_none()
                    && std::env::var("TERM").as_deref() != Ok("dumb")
            }
        };
        let (accent, reset) = if color {
            ("\x1b[36m", "\x1b[0m")
        } else {
            ("", "")
        };
        eprintln!("{accent}http://{address}{reset}  ·  Ctrl+C to stop");
    }
    Ok(listener)
}

pub fn listen_with_workers<B: AsRef<str>>(
    host: &str,
    port: u16,
    count: usize,
    entry: Option<fn()>,
    streaming: impl Fn(&str, &str) -> bool,
    callback: impl Fn(Incoming) -> Outgoing<B>,
) -> crate::Result<()> {
    let error = |e: io::Error| ("KHTTP2001", e.to_string());
    if !(1..=64).contains(&count) {
        return Err(("KHTTP1106", "workers must be between 1 and 64".into()));
    }
    let (pool, id) = match WORKER_POOL.take() {
        Some(pool) => pool,
        None => {
            if count > 1 && entry.is_none() {
                return Err((
                    "KHTTP1106",
                    "multiple workers require a native executable".into(),
                ));
            }
            let listener = bind(host, port)?;
            let pool = Arc::new(Pool {
                workers: (0..count).map(|_| OnceLock::new()).collect(),
                acceptor: OnceLock::new(),
                needs_worker: AtomicBool::new(false),
            });
            // No runtime starts until every thread has been created successfully.
            let mut starts = Vec::new();
            for id in 1..count {
                let (start, ready) = std::sync::mpsc::channel();
                let run = entry.unwrap();
                std::thread::Builder::new()
                    .name(format!("kyna-http-{id}"))
                    .spawn(move || {
                        if let Ok(pool) = ready.recv() {
                            WORKER_POOL.set(Some((pool, id)));
                            run();
                        }
                    })
                    .map_err(error)?;
                starts.push(start);
            }
            let acceptor = pool.clone();
            std::thread::Builder::new()
                .name("kyna-accept".into())
                .spawn(move || {
                    acceptor.accept(listener);
                })
                .map_err(error)?;
            for start in starts {
                start
                    .send(pool.clone())
                    .map_err(|_| ("KHTTP2001", "worker startup failed".into()))?;
            }
            (pool, 0)
        }
    };
    serve(pool, id, streaming, callback).map_err(error)
}

const IDLE_LIMIT: usize = 256;
const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

struct Worker {
    wake: mio::Waker,
    slot: Mutex<Slot>,
    assigned: Condvar,
}

enum Slot {
    Busy,
    Waiting,
    Polling,
    Assigned(TcpStream),
}

struct Pool {
    workers: Vec<OnceLock<Worker>>,
    acceptor: OnceLock<std::thread::Thread>,
    needs_worker: AtomicBool,
}

impl Pool {
    fn accept(&self, listener: TcpListener) {
        self.acceptor.set(std::thread::current()).unwrap();
        let mut cursor = 0;
        'accept: loop {
            let stream = match listener.accept() {
                Ok((stream, _)) => stream,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted
                    ) =>
                {
                    continue
                }
                Err(e) => {
                    eprintln!("KHTTP2001: accept: {e}");
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
            let mut waiting = false;
            loop {
                for _ in 0..self.workers.len() {
                    let next = &self.workers[cursor];
                    cursor = (cursor + 1) % self.workers.len();
                    let Some(worker) = next.get() else { continue };
                    let mut slot = worker.slot.lock().unwrap();
                    if matches!(*slot, Slot::Waiting | Slot::Polling) {
                        let polling = matches!(*slot, Slot::Polling);
                        if waiting {
                            self.needs_worker.store(false, Ordering::Relaxed);
                        }
                        *slot = Slot::Assigned(stream);
                        drop(slot);
                        if polling {
                            let _ = worker.wake.wake();
                        } else {
                            worker.assigned.notify_one();
                        }
                        continue 'accept;
                    }
                }
                // Only request wakeups when every worker is busy. Rescan after
                // publishing to cover workers that became idle in the meantime.
                if waiting {
                    std::thread::park();
                } else {
                    self.needs_worker.store(true, Ordering::SeqCst);
                    waiting = true;
                }
            }
        }
    }
}

fn serve<B: AsRef<str>>(
    pool: Arc<Pool>,
    id: usize,
    streaming: impl Fn(&str, &str) -> bool,
    callback: impl Fn(Incoming) -> Outgoing<B>,
) -> io::Result<()> {
    let mut poll = Poll::new()?;
    let wake = mio::Waker::new(poll.registry(), Token(0))?;
    let worker = pool.workers[id].get_or_init(|| Worker {
        wake,
        slot: Mutex::new(Slot::Busy),
        assigned: Condvar::new(),
    });
    let mut events = Events::with_capacity(128);
    let mut idle = BTreeMap::<Token, (Parked, Instant)>::new();
    let mut token = 0usize;
    let mut sweep = Instant::now() + IDLE_TIMEOUT;
    let mut buffer = Vec::new();
    loop {
        let mut slot = worker.slot.lock().unwrap();
        *slot = if idle.is_empty() {
            Slot::Waiting
        } else {
            Slot::Polling
        };
        if pool.needs_worker.load(Ordering::SeqCst) {
            if let Some(acceptor) = pool.acceptor.get() {
                acceptor.unpark();
            }
        }
        if idle.is_empty() {
            // Only a handoff can wake a worker without registered sockets.
            events.clear();
            slot = worker
                .assigned
                .wait_while(slot, |s| matches!(s, Slot::Waiting))
                .unwrap();
        } else {
            drop(slot);
            let timeout = sweep.saturating_duration_since(Instant::now());
            let result = poll.poll(&mut events, Some(timeout));
            slot = worker.slot.lock().unwrap();
            if let Err(e) = result {
                if e.kind() != io::ErrorKind::Interrupted {
                    *slot = Slot::Busy;
                    return Err(e);
                }
                events.clear();
            }
        }
        // Withdraw availability and claim a concurrent handoff together.
        let accepted = match std::mem::replace(&mut *slot, Slot::Busy) {
            Slot::Assigned(stream) => Some(stream),
            _ => None,
        };
        drop(slot);
        let now = Instant::now();
        if now >= sweep {
            idle.retain(|_, (_, deadline)| *deadline > now);
            sweep = now + Duration::from_secs(1);
        }
        let new_connection = accepted.map(|stream| {
            token = token.wrapping_add(1).max(1);
            (Token(token), Some(stream))
        });
        // One worker owns each persistent connection. Its token stays stable
        // until close, so a readiness event cannot target a recycled descriptor.
        let ready = events.iter().map(|event| (event.token(), None));
        for (key, accepted) in new_connection.into_iter().chain(ready) {
            let is_new = accepted.is_some();
            let stream = match accepted {
                Some(stream) => stream,
                None => {
                    let Some((socket, _)) = idle.remove(&key) else {
                        continue;
                    };
                    let Ok(stream) = resume(socket, &poll) else {
                        continue;
                    };
                    stream
                }
            };
            if let Some((stream, expires)) = handle(
                stream,
                &mut buffer,
                idle.len() < IDLE_LIMIT,
                &streaming,
                &callback,
            ) {
                if idle.len() < IDLE_LIMIT {
                    if let Ok(socket) = park(stream, key, &poll, is_new) {
                        idle.insert(key, (socket, expires));
                    }
                }
            }
        }
    }
}

fn handle<B: AsRef<str>>(
    stream: TcpStream,
    buffer: &mut Vec<u8>,
    allow_keep: bool,
    streaming: &impl Fn(&str, &str) -> bool,
    callback: &impl Fn(Incoming) -> Outgoing<B>,
) -> Option<(TcpStream, Instant)> {
    let mut last_active = Instant::now();
    let mut reader = Reader {
        stream,
        data: std::mem::take(buffer),
        deadline: last_active + REQUEST_TIMEOUT,
    };
    // Drain a readable edge, including pipelined requests. Silent peers stay
    // parked. Partial requests use the normal deadline-aware blocking reader.
    let keep = loop {
        if reader.data.is_empty() {
            match read_initial(&reader.stream, &mut reader.data) {
                Ok(0) => break false,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => break e.kind() == io::ErrorKind::WouldBlock,
            }
        }
        if !matches!(
            serve_one(&mut reader, allow_keep, streaming, callback),
            Ok(true)
        ) {
            break false;
        }
        last_active = Instant::now();
        reader.deadline = last_active + REQUEST_TIMEOUT;
    };
    reader.data.clear();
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
pub(super) fn read_ready(stream: &TcpStream, data: &mut [u8]) -> io::Result<usize> {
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
pub(super) fn read_ready(mut stream: &TcpStream, data: &mut [u8]) -> io::Result<usize> {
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
