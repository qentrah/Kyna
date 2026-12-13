//! Only sockets cross the bounded channel. Each callback is built, invoked
//! and dropped on one worker, so neither callback nor request needs Send.
use super::{connection, BodyStream, Incoming, Outgoing, REQUEST_TIMEOUT};
use std::net::TcpStream;
use std::sync::{mpsc, Mutex};
use std::time::Instant;

pub fn listen_workers<F, H>(
    host: &str,
    port: u16,
    streaming: bool,
    count: usize,
    factory: F,
) -> crate::Result<()>
where
    F: Fn() -> crate::Result<H> + Sync,
    H: Fn(Incoming, Option<BodyStream>) -> Outgoing,
{
    if !(1..=32).contains(&count) {
        return Err(("KHTTP1109", "worker count must be 1 through 32".into()));
    }
    let listener = super::bind(host, port)?;
    run(count, streaming, factory, |send| {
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

fn run<F, H>(
    count: usize,
    streaming: bool,
    factory: F,
    accept: impl FnOnce(mpsc::SyncSender<Job>) -> crate::Result<()>,
) -> crate::Result<()>
where
    F: Fn() -> crate::Result<H> + Sync,
    H: Fn(Incoming, Option<BodyStream>) -> Outgoing,
{
    let (send, jobs) = mpsc::sync_channel::<Job>(count);
    let jobs = Mutex::new(jobs);
    let (ready, startup) = mpsc::channel();
    let jobs = &jobs;
    let factory = &factory;
    std::thread::scope(move |scope| {
        // Drop the sender before joining workers on every exit path.
        let send = send;
        for id in 0..count {
            let ready = ready.clone();
            std::thread::Builder::new()
                .name(format!("kyna-http-{id}"))
                .spawn_scoped(scope, move || {
                    let handler = factory();
                    let _ = ready.send(handler.as_ref().map(|_| ()).map_err(Clone::clone));
                    drop(ready);
                    let Ok(handler) = handler else { return };
                    loop {
                        let job = jobs.lock().unwrap().recv();
                        let Ok((mut socket, accepted)) = job else {
                            break;
                        };
                        let timeout = REQUEST_TIMEOUT.saturating_sub(accepted.elapsed());
                        let _ = connection(&mut socket, timeout, streaming, &handler);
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
            |send| {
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
