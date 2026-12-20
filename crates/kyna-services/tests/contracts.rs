use kyna_services::{
    fetch, json, json_parse, parse_ip, query, toml_parse, toml_stringify, xml_parse, xml_stringify,
};
use std::io::{Read, Write};

#[test]
fn document_round_trips_and_reports_format_errors() {
    let cfg = toml_parse("title='Kyna'\n[server]\nport=8080\n").unwrap();
    assert_eq!(toml_parse(&toml_stringify(&cfg).unwrap()).unwrap(), cfg);
    let tree =
        xml_parse("<project version='1'><name>Kyna &amp; Rust</name><files count='2'/></project>")
            .unwrap();
    assert_eq!(tree["children"][0]["text"], "Kyna & Rust");
    assert_eq!(xml_parse(&xml_stringify(&tree).unwrap()).unwrap(), tree);
    assert_eq!(json_parse("{broken}").unwrap_err().0, "K5100");
    assert_eq!(xml_parse("<root>").unwrap_err().0, "KFORMAT1101");
    assert_eq!(toml_parse("broken = [").unwrap_err().0, "KFORMAT1001");
}

#[test]
fn http_status_headers_and_request_body() {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/items", listener.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = vec![];
        let mut buf = [0; 1024];
        while !request.ends_with(b"payload") {
            let n = s.read(&mut buf).unwrap();
            assert_ne!(n, 0);
            request.extend_from_slice(&buf[..n]);
        }
        let request = String::from_utf8(request).unwrap().to_ascii_lowercase();
        assert!(request.starts_with("post /items"));
        assert!(request.contains("x-kyna: yes"));
        s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 5\r\nX-Reply: here\r\nConnection: close\r\n\r\nhello").unwrap();
    });
    let result = fetch(
        &url,
        &json!({"method":"POST","headers":{"X-Kyna":"yes"},"body":"payload","timeout":5000}),
    )
    .unwrap();
    worker.join().unwrap();
    assert_eq!(result["status"], 404);
    assert_eq!(result["ok"], false);
    assert_eq!(result["headers"]["x-reply"], "here");
    assert_eq!(result["__kynaResponseBody"], "hello");
    assert_eq!(
        fetch("mock://kyna/users", &json!({"timeout":0}))
            .unwrap_err()
            .0,
        "KNET1002"
    );
    assert_eq!(parse_ip("001.2.3.4").as_deref(), Some("1.2.3.4"));
}

#[test]
#[ignore = "requires a local PostgreSQL test database"]
fn live_postgres_binds_scalars_and_decodes_rows() {
    let url = std::env::var("KYNA_TEST_DATABASE_URL").unwrap();
    let r=query(&url,"SELECT $1::int8 AS n, $2::text AS name, $3::bool AS flag, $4::float8 AS real, $5::text AS absent",
        &json!([42,"O'Brien",true,2.5,null])).unwrap();
    assert_eq!(
        r,
        json!({"command":"SELECT 1","affectedRows":1,"rows":[{"n":42,"name":"O'Brien","flag":true,"real":2.5,"absent":null}]})
    );
}

#[test]
fn keep_alive_is_stateless_across_calls_and_honors_new_deadlines() {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::time::Duration;
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let worker = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        for i in 0..2 {
            let mut input = BufReader::new(&socket);
            let mut line = String::new();
            while input.read_line(&mut line).unwrap() > 0 && !line.ends_with("\r\n\r\n") {}
            assert!(line.starts_with("GET / HTTP/1.1"));
            assert_eq!(line.to_lowercase().contains("authorization:"), i == 0);
            assert!(!line.to_lowercase().contains("cookie:"));
            if i == 0 {
                socket
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nSet-Cookie: test=one\r\nContent-Length: 2\r\n\r\nok",
                    )
                    .unwrap();
            } else {
                std::thread::sleep(Duration::from_millis(200));
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
        }
    });
    let first = fetch(
        &url,
        &json!({"timeout":3000,"headers":{"Authorization":"fixture"}}),
    )
    .unwrap();
    assert_eq!(first["__kynaResponseBody"], "ok");
    let error = kyna_services::request(&url, &json!({"timeout":50})).unwrap_err();
    assert_eq!(error.code, "KNET2001");
    assert_eq!(error.kind, "timeout");
    worker.join().unwrap();
}

#[test]
fn sqlite_batch_rejects_manual_commits_and_invalid_parameters() {
    use kyna_services::transaction;
    let folder = std::env::temp_dir().join(format!("kyna-sqlite-test-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let url = format!("sqlite:{}", folder.join("test.db").display());
    query(&url, "CREATE TABLE items(n INTEGER)", &json!([])).unwrap();
    for sql in ["COMMIT", "END", "SAVEPOINT bypass", "SELECT 1; SELECT 2"] {
        let steps = json!([{"sql":"INSERT INTO items VALUES (?)", "params":[1]}, {"sql":sql}]);
        assert_eq!(transaction(&url, &steps).unwrap_err().0, "KDB2001");
        assert_eq!(
            query(&url, "SELECT * FROM items", &json!([])).unwrap()["rows"],
            json!([])
        );
    }
    assert_eq!(
        query(&url, "SELECT ?", &json!([{}])).unwrap_err().0,
        "KDB1002"
    );
    assert_eq!(
        query(
            &url,
            "SELECT ? AS n, ? AS f, ? AS b",
            &json!([null, 2.25, true])
        )
        .unwrap()["rows"],
        json!([{"n":null,"f":2.25,"b":1}])
    );
    std::fs::remove_dir_all(folder).unwrap();
}
