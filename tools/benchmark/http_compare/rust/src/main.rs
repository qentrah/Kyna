use std::env;
use tiny_http::{Response, Server};

fn main() {
    let port = env::var("KYNA_SERVER_PORT").unwrap();
    let upstream = env::var("UPSTREAM").unwrap();
    let server = Server::http(format!("127.0.0.1:{port}")).unwrap();
    let agent = ureq::Agent::new_with_defaults();
    let large = "x".repeat(131072);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                for request in server.incoming_requests() {
                    let body = match request.url() {
                        "/large" => large.clone(),
                        "/small" => "xx".to_owned(),
                        "/health" => "ready".to_owned(),
                        "/plain" => agent
                            .get(&upstream)
                            .call()
                            .unwrap()
                            .body_mut()
                            .read_to_string()
                            .unwrap(),
                        _ => {
                            request.respond(Response::empty(404)).unwrap();
                            continue;
                        }
                    };
                    request.respond(Response::from_string(body)).unwrap();
                }
            });
        }
    });
}
