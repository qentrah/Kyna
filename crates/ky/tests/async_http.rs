use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    process::Command,
};

#[test]
fn http_futures_overlap_and_keep_the_response_contract() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let source = r#"
        const first=schedule(fetchAsync("URL/first",{timeout:5000}));
        const second=schedule(fetchAsync("URL/second"));
        if(responseText(await first)!="OK" || responseText(await second)!="OK"){throw "response";}
    "#
    .replace("URL", &url);
    // Neither request can finish until both have reached the listener.
    let worker = std::thread::spawn(move || {
        for _ in 0..2 {
            let a = server.accept().unwrap().0;
            let b = server.accept().unwrap().0;
            for mut stream in [a, b] {
                let mut reader = BufReader::new(&stream);
                loop {
                    let mut line = String::new();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                }
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                    )
                    .unwrap();
            }
        }
    });
    kyna_sdk::Session::default().submit(&source).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("requests.ky");
    std::fs::write(&program, source).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_ky"))
        .arg("run")
        .arg(program)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    worker.join().unwrap();
}
