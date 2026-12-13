"""Native CLI check for incremental uploads, independent workers and socket reuse."""
import http.client
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time


SOURCE = """
include http;
const app = http.server({workers: 2});
fn upload(req: any): any {
    const first = req.readChunk();
    writeFile("arrived", "ready");
    const second = req.readChunk();
    return http.json([first, second, req.readChunk()]);
}
fn health(req: any): any { return http.response("ok"); }
fn echoBody(req: any): any { return http.response(req.body); }
fn summary(req: any): any { return http.json(req.readSummary()); }
app.postStream("/summary", summary);
app.postStream("/upload", upload);
app.post("/echo", echoBody);
fn install(req: any): any {
    app.get("/installed", health);
    collectGarbage();
    return http.response("registered");
}
app.get("/install", install);
app.get("/health", health);
fn path(req: any): any { return http.response(req.path); }
fn method(req: any): any { return http.response(req.method); }
app.get("/item/:id", path);
app.post("/method", method);
fn rewrite(req: any): any { req.body = "changed"; return null; }
app.use(rewrite);
app.post("/rewritten", echoBody);
app.listen();
"""


def verify(port, work):
    deadline = time.monotonic() + 10
    upload = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
    while True:
        try:
            upload.connect()
            break
        except ConnectionRefusedError:
            if time.monotonic() > deadline:
                raise
            time.sleep(.01)
    upload.putrequest("POST", "/upload")
    upload.putheader("Transfer-Encoding", "chunked")
    upload.endheaders()
    upload.send(b"2\r\n\x00\xff\r\n")
    while not (work / "arrived").exists():
        if time.monotonic() > deadline:
            raise TimeoutError("handler did not see the first chunk")
        time.sleep(.01)
    # Another worker must respond before the first handler can finish.
    other = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
    other.request("GET", "/health")
    assert other.getresponse().read() == b"ok"
    upload.send(b"2\r\nKy\r\n0\r\n\r\n")
    original = upload.sock
    assert json.loads(upload.getresponse().read()) == [[0, 255], [75, 121], []]
    upload.request("POST", "/summary", body=bytes(range(256)) * 4096)
    assert json.loads(upload.getresponse().read()) == {"bytes": 1048576, "checksum": 133693440}
    upload.request("POST", "/echo", body=b"buffered")
    assert upload.getresponse().read() == b"buffered"
    assert upload.sock is original
    # Registration during dispatch creates a new route snapshot on this worker.
    upload.request("GET", "/install")
    assert upload.getresponse().read() == b"registered"
    upload.request("GET", "/installed")
    assert upload.getresponse().read() == b"ok"
    assert upload.sock is original
    upload.request("GET", "/health", headers={"Connection": "close"})
    assert upload.getresponse().read() == b"ok"
    assert upload.sock is None
    for verb, path, expected in [
        ("GET", "/item/42?skip=1", b"/item/42"),
        ("POST", "/method", b"POST"),
        ("POST", "/rewritten", b"changed"),
    ]:
        other.request(verb, path)
        assert other.getresponse().read() == expected
    other.close()

    # Hold both workers inside handlers. A pending connection must make
    # progress when just one worker returns to the pool.
    blocked = []
    for _ in range(2):
        (work / "arrived").unlink()
        client = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
        client.putrequest("POST", "/upload")
        client.putheader("Transfer-Encoding", "chunked")
        client.endheaders()
        client.send(b"1\r\nA\r\n")
        blocked.append(client)
        deadline = time.monotonic() + 3
        while not (work / "arrived").exists():
            if time.monotonic() > deadline:
                raise TimeoutError("worker did not enter handler")
            time.sleep(.01)
    pending = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
    pending.request("GET", "/health")
    for index, client in enumerate(blocked):
        client.send(b"1\r\nB\r\n0\r\n\r\n")
        assert json.loads(client.getresponse().read()) == [[65], [66], []]
        if index == 0:
            assert pending.getresponse().read() == b"ok"
            pending.close()
        client.close()

    # A partial fixed-length body must stop before the next request, even
    # when the two arrive together and the body spans multiple large reads.
    for size in (17, 65537, 1048576):
        payload = (b"ky\0" * (size // 3 + 1))[:size]
        with socket.create_connection(("127.0.0.1", port), timeout=3) as client:
            client.sendall(
                f"POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: {size}\r\n\r\n".encode()
                + payload[:7]
            )
            client.sendall(payload[7:] + b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            with client.makefile("rb") as responses:
                for expected in (payload, b"ok"):
                    assert responses.readline().startswith(b"HTTP/1.1 200 ")
                    while (line := responses.readline()) != b"\r\n":
                        assert line
                    assert responses.read(len(expected)) == expected
                assert responses.read() == b""

    with socket.create_connection(("127.0.0.1", port), timeout=3) as client:
        client.sendall(b"POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 65537\r\n\r\nshort")
        client.shutdown(socket.SHUT_WR)
        response = http.client.HTTPResponse(client)
        response.begin()
        assert response.status == 400

    # A single readability event can contain more than one input buffer.
    with socket.create_connection(("127.0.0.1", port), timeout=3) as pipeline:
        request = b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n"
        last = b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        pipeline.sendall(request * 240 + last)
        with pipeline.makefile("rb") as responses:
            for _ in range(241):
                assert responses.readline().startswith(b"HTTP/1.1 200 ")
                while (line := responses.readline()) != b"\r\n":
                    assert line
                assert responses.read(2) == b"ok"
            assert responses.read() == b""

    # More silent TCP connections than workers must leave the server responsive.
    silent = [socket.create_connection(("127.0.0.1", port), timeout=2) for _ in range(4)]
    try:
        health = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
        health.request("GET", "/health")
        assert health.getresponse().read() == b"ok"
        health.close()
        silent[0].sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        response = http.client.HTTPResponse(silent[0])
        response.begin()
        assert response.read() == b"ok"
    finally:
        for client in silent:
            client.close()


def main():
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        source = work / "app.ky"
        source.write_text(SOURCE)
        binary = work / ("server.exe" if os.name == "nt" else "server")
        subprocess.run([sys.argv[1], "build", source, "-o", binary], check=True)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        env = dict(os.environ, KYNA_SERVER_HOST="127.0.0.1", KYNA_SERVER_PORT=str(port))
        server = subprocess.Popen([binary], cwd=work, env=env)
        try:
            verify(port, work)
        finally:
            server.terminate()
            server.wait(timeout=5)


if __name__ == "__main__":
    main()
