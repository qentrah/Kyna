use http_body_util::{BodyExt, Full};
use hyper::{
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
    Request, Response,
};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;

async fn handle(req: Request<Incoming>) -> Result<Response<Full<Bytes>>, hyper::Error> {
    let data = match (req.method().as_str(), req.uri().path()) {
        ("GET", "/health") => Bytes::from_static(b"ok"),
        ("POST", "/echo") => req.into_body().collect().await?.to_bytes(),
        _ => {
            return Ok(Response::builder()
                .status(404)
                .body(Full::default())
                .unwrap())
        }
    };
    Ok(Response::builder()
        .header("content-type", "text/plain; charset=utf-8")
        .body(Full::new(data))
        .unwrap())
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("KYNA_SERVER_PORT").unwrap();
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    loop {
        let (stream, _) = listener.accept().await?;
        tokio::spawn(async move {
            let _ = http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service_fn(handle))
                .await;
        });
    }
}
