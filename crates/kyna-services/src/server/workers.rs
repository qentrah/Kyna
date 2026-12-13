//! Only sockets cross the bounded channel. Each callback is built, invoked
//! and dropped on one worker, so neither callback nor request needs Send.
use super::{serve_one, BodyStream, Incoming, Outgoing, Reader, HEADER_LIMIT, REQUEST_TIMEOUT};
mod connections;
pub(super) use connections::read_ready;
use connections::serve;
use mio::{Interest, Poll, Token};
use std::io;

use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use std::time::Instant;

pub fn listen_workers<F, H, B: AsRef<str>>(
    host: &str,
    port: u16,
    streaming: bool,
    count: usize,
    factory: F,
) -> crate::Result<()>
where
    F: Fn() -> crate::Result<H> + Sync,
    H: Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
{
    if !(1..=32).contains(&count) {
        return Err(("KHTTP1109", "worker count must be 1 through 32".into()));
    }
    let listener = super::bind(host, port)?;
    run(count, streaming, factory, |mut send| {
        super::announce(&listener)?;
        for client in listener.incoming() {
            let socket = client.map_err(|e| ("KHTTP2001", format!("accept: {e}")))?;
            // One queued socket per worker. Backpressure then reaches accept.
            send.send((socket, Instant::now()))
                .map_err(|_| ("KHTTP2001", "HTTP workers exited".into()))?;
        }
        Ok(())
    })
}

type Job = (TcpStream, Instant);
const IDLE_LIMIT: usize = 256;
const IDLE_TIMEOUT: Duration = Duration::from_secs(5);

fn socket_error(error: io::Error) -> crate::Error {
    ("KHTTP2001", error.to_string())
}

const BUSY: u8 = 0;
const PARKED: u8 = 1;
const POLLING: u8 = 2;

struct Worker {
    wake: mio::Waker,
    thread: std::thread::Thread,
    available: AtomicU8,
}

impl Worker {
    fn notify(&self) -> bool {
        match self.available.swap(BUSY, Ordering::SeqCst) {
            PARKED => self.thread.unpark(),
            POLLING => {
                let _ = self.wake.wake();
            }
            _ => return false,
        }
        true
    }
}

struct Queue {
    jobs: Mutex<mpsc::Receiver<Job>>,
    pending: AtomicUsize,
    closed: AtomicBool,
    workers: Vec<OnceLock<Worker>>,
}

impl Queue {
    fn claim(&self) -> Result<Job, mpsc::TryRecvError> {
        // Persistent requests need no queue lock while the acceptor is idle.
        let closed = self.closed.load(Ordering::SeqCst);
        if self.pending.load(Ordering::SeqCst) == 0 {
            return Err(if closed {
                mpsc::TryRecvError::Disconnected
            } else {
                mpsc::TryRecvError::Empty
            });
        }
        let jobs = self.jobs.lock().unwrap();
        // A racing worker may already have taken the last advertised job.
        if self.pending.load(Ordering::SeqCst) == 0 {
            return Err(if self.closed.load(Ordering::SeqCst) {
                mpsc::TryRecvError::Disconnected
            } else {
                mpsc::TryRecvError::Empty
            });
        }
        let job = jobs.try_recv()?;
        self.pending.fetch_sub(1, Ordering::SeqCst);
        Ok(job)
    }
}

// Only a worker with room to park a silent client takes a new socket.
// Saturated workers keep processing their existing peers.
struct Dispatch<'a> {
    tx: mpsc::SyncSender<Job>,
    queue: &'a Queue,
    cursor: usize,
}

impl Dispatch<'_> {
    fn notify(&mut self) {
        self.queue.pending.fetch_add(1, Ordering::SeqCst);
        for _ in 0..self.queue.workers.len() {
            let worker = self.queue.workers[self.cursor].get().unwrap();
            self.cursor = (self.cursor + 1) % self.queue.workers.len();
            if worker.notify() {
                break;
            }
        }
    }

    fn send(&mut self, job: Job) -> Result<(), mpsc::SendError<Job>> {
        self.tx.send(job)?;
        self.notify();
        Ok(())
    }

    #[cfg(test)]
    fn try_send(&mut self, job: Job) -> Result<(), mpsc::TrySendError<Job>> {
        self.tx.try_send(job)?;
        self.notify();
        Ok(())
    }
}

impl Drop for Dispatch<'_> {
    fn drop(&mut self) {
        self.queue.closed.store(true, Ordering::SeqCst);
        for worker in self.queue.workers.iter().filter_map(OnceLock::get) {
            worker.notify();
        }
    }
}

fn run<F, H, B: AsRef<str>>(
    count: usize,
    streaming: bool,
    factory: F,
    accept: impl FnOnce(Dispatch<'_>) -> crate::Result<()>,
) -> crate::Result<()>
where
    F: Fn() -> crate::Result<H> + Sync,
    H: Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
{
    let (tx, jobs) = mpsc::sync_channel::<Job>(count);
    let queue = Queue {
        jobs: Mutex::new(jobs),
        pending: AtomicUsize::new(0),
        closed: AtomicBool::new(false),
        workers: (0..count).map(|_| OnceLock::new()).collect(),
    };
    let queue = &queue;
    let (ready, startup) = mpsc::channel();
    std::thread::scope(|scope| {
        let send = Dispatch {
            tx,
            queue,
            cursor: 0,
        };
        for (id, slot) in queue.workers.iter().enumerate() {
            let ready = ready.clone();
            let factory = &factory;
            std::thread::Builder::new()
                .name(format!("kyna-http-{id}"))
                .spawn_scoped(scope, move || {
                    let setup = factory().and_then(|handler| {
                        let poll = Poll::new().map_err(socket_error)?;
                        let wake =
                            mio::Waker::new(poll.registry(), Token(0)).map_err(socket_error)?;
                        let worker = slot.get_or_init(|| Worker {
                            wake,
                            thread: std::thread::current(),
                            available: AtomicU8::new(BUSY),
                        });
                        Ok((handler, poll, worker))
                    });
                    let _ = ready.send(setup.as_ref().map(|_| ()).map_err(Clone::clone));
                    drop(ready);
                    let Ok((handler, poll, worker)) = setup else {
                        return;
                    };
                    let source = Source::Queue { queue, worker };
                    if let Err(e) = serve(poll, source, streaming, &handler) {
                        eprintln!("KHTTP2001: worker poll: {e}");
                    }
                })
                .map_err(|e| ("KHTTP2001", format!("start HTTP worker: {e}")))?;
        }
        drop(ready);
        for _ in 0..count {
            startup
                .recv()
                .map_err(|_| ("KHTTP2001", "worker setup stopped".into()))??;
        }
        accept(send)
    })
}

pub(super) fn listen_serial<B: AsRef<str>>(
    host: &str,
    port: u16,
    streaming: bool,
    handler: impl Fn(Incoming, Option<BodyStream>) -> Outgoing<B>,
) -> crate::Result<()> {
    let listener = super::bind(host, port)?;
    listener.set_nonblocking(true).map_err(socket_error)?;
    let poll = Poll::new().map_err(socket_error)?;
    let mut source = mio::net::TcpListener::from_std(listener.try_clone().map_err(socket_error)?);
    poll.registry()
        .register(&mut source, Token(0), Interest::READABLE)
        .map_err(socket_error)?;
    super::announce(&listener)?;
    serve(poll, Source::Listener(source), streaming, &handler).map_err(socket_error)
}

enum Source<'a> {
    Listener(mio::net::TcpListener),
    Queue {
        queue: &'a Queue,
        worker: &'a Worker,
    },
}

impl Source<'_> {
    fn next(&self, empty: bool) -> io::Result<Result<Job, mpsc::TryRecvError>> {
        match self {
            Self::Listener(listener) => match listener.accept() {
                Ok((socket, _)) => {
                    let stream: TcpStream = socket.into();
                    stream.set_nonblocking(false)?;
                    Ok(Ok((stream, Instant::now())))
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    Ok(Err(mpsc::TryRecvError::Empty))
                }
                Err(e) => Err(e),
            },
            Self::Queue { queue, worker } => {
                // Publish availability before the pending check. Either the
                // acceptor observes this worker or we see its queued socket.
                worker
                    .available
                    .store(if empty { PARKED } else { POLLING }, Ordering::SeqCst);
                let job = queue.claim();
                if job.is_ok() {
                    worker.available.store(BUSY, Ordering::SeqCst);
                }
                Ok(job)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn setup_failure_joins_other_workers_before_accept() {
        let count = AtomicUsize::new(0);
        let result = run(
            3,
            false,
            || {
                if count.fetch_add(1, Ordering::Relaxed) == 1 {
                    return Err(("KHTTP1110", "setup failed".into()));
                }
                Ok(|_, _| Outgoing::text(200, "ok"))
            },
            |_| panic!("must not accept with incomplete setup"),
        );
        assert_eq!(result.unwrap_err().0, "KHTTP1110");
        assert_eq!(count.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn one_queued_socket_per_worker_and_drain_on_close() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let connect = || {
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            client
                .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
                .unwrap();
            (client, (listener.accept().unwrap().0, Instant::now()))
        };
        let (entered, started) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let resume = Mutex::new(resume);
        let mut clients = vec![];
        run(
            1,
            false,
            || {
                let local = Rc::new(std::cell::Cell::new(0));
                let entered = entered.clone();
                let resume = &resume;
                Ok(move |_, _| {
                    local.set(local.get() + 1);
                    if local.get() == 1 {
                        entered.send(()).unwrap();
                        resume
                            .lock()
                            .unwrap()
                            .recv_timeout(Duration::from_secs(5))
                            .unwrap();
                    }
                    Outgoing::text(200, local.get().to_string())
                })
            },
            |mut send| {
                let (client, first) = connect();
                clients.push(client);
                send.send(first).unwrap();
                started.recv_timeout(Duration::from_secs(5)).unwrap();
                let (client, second) = connect();
                clients.push(client);
                send.try_send(second).unwrap();
                let (_client, third) = connect();
                assert!(matches!(
                    send.try_send(third),
                    Err(mpsc::TrySendError::Full(_))
                ));
                release.send(()).unwrap();
                Ok(())
            },
        )
        .unwrap();
        for (index, mut client) in clients.into_iter().enumerate() {
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            assert!(response.ends_with(&format!("\r\n\r\n{}", index + 1)));
        }
    }
}
