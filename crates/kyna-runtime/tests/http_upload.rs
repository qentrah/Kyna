#![cfg(feature = "interactive")]

use kyna_runtime::{
    array_index_value, closure, invoke, member, object, service_server_options, value_len, Globals,
    Value,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

// Measure the server in a separate process so client buffers are never counted.
struct CountingAllocator;
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Every allocation and deallocation uses System with the original layout.
// The counters are allocation-free and never access the returned memory.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCATED.fetch_add(layout.size(), Relaxed);
            let live = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(live, Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }
}

fn serve() {
    let globals = Globals::default();
    let app = Value::Object(service_server_options(object(vec![(
        "streamBody".into(),
        true.into(),
    )])));
    for path in ["/array", "/summary"] {
        let handler = closure(1, vec![], move |_, globals, depth, mut args| {
            let request = args.pop().unwrap();
            let chunk = member(request.clone(), "read");
            let summary = member(request, "readSummary");
            let start = LIVE.load(Relaxed);
            PEAK.store(start, Relaxed);
            ALLOCATED.store(0, Relaxed);
            let (mut bytes, mut sum) = (0, 0);
            if path == "/summary" {
                let result = invoke(globals, summary.clone(), depth, vec![]);
                let Value::Int(count) = member(result.clone(), "bytes") else {
                    panic!()
                };
                let Value::Int(checksum) = member(result, "checksum") else {
                    panic!()
                };
                (bytes, sum) = (count, checksum);
            } else {
                loop {
                    let result = invoke(globals, chunk.clone(), depth, vec![Value::Int(8192)]);
                    let n = value_len(result.clone());
                    if n == 0 {
                        break;
                    }
                    let Value::Array(array) = result else {
                        panic!()
                    };
                    for i in 0..n {
                        let Value::Int(byte) = array_index_value(&array, i) else {
                            panic!()
                        };
                        sum += byte;
                    }
                    bytes += n;
                }
            }
            let total = ALLOCATED.load(Relaxed);
            let peak = PEAK.load(Relaxed) - start;
            assert_eq!(
                value_len(invoke(globals, chunk, depth, vec![Value::Int(8192)])),
                0
            );
            let eof = invoke(globals, summary, depth, vec![]);
            assert!(matches!(member(eof.clone(), "bytes"), Value::Int(0)));
            assert!(matches!(member(eof, "checksum"), Value::Int(0)));
            Value::Text(format!("{bytes} {sum} {total} {peak}").into())
        });
        invoke(
            &globals,
            member(app.clone(), "post"),
            0,
            vec![Value::Text(path.into()), handler],
        );
    }
    invoke(&globals, member(app, "listen"), 0, vec![]);
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn compare_stream_reads() {
    if std::env::var_os("KYNA_UPLOAD_TEST_SERVER").is_some() {
        serve();
        return;
    }
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut server = Server(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "compare_stream_reads", "--nocapture"])
            .env("KYNA_UPLOAD_TEST_SERVER", "1")
            .env("KYNA_SERVER_HOST", "127.0.0.1")
            .env("KYNA_SERVER_PORT", address.port().to_string())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while TcpStream::connect(address).is_err() {
        assert!(server.0.try_wait().unwrap().is_none() && Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    let upload = |path: &str, data: &[u8], complete: bool, status: u16| {
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        client
            .set_write_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(client, "POST /{path} HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n", data.len()).unwrap();
        client.write_all(data).unwrap();
        if complete {
            client.write_all(b"\r\n0\r\n\r\n").unwrap();
        }
        client.shutdown(Shutdown::Write).unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(
            response.starts_with(&format!("HTTP/1.1 {status} ")),
            "{response}"
        );
        response.split_once("\r\n\r\n").unwrap().1.to_owned()
    };
    let payload = (0..=255u8).cycle().take(1024 * 1024).collect::<Vec<_>>();
    let measure = |path| {
        let response = upload(path, &payload, true, 200);
        let values: Vec<usize> = response
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(values[0], payload.len());
        assert_eq!(values[1], 4096 * (255 * 256 / 2));
        println!(
            "{path} allocated {} bytes, peak incremental live {} bytes",
            values[2], values[3]
        );
        (values[2], values[3])
    };
    let array = measure("array");
    let summary = measure("summary");
    assert!(summary.0 < array.0 && summary.1 < array.1);
    upload("summary", &[0, 255], false, 400);
    upload("summary", &vec![0; payload.len() + 1], false, 413);
}
