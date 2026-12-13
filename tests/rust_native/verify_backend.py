#!/usr/bin/env python3
"""Run the Rust-compiled backend template and exercise its HTTP router on loopback."""
import http.client
import json
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def request(port, method, path, body=None, headers=None):
    with_connection = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
    try:
        with_connection.request(method, path, body, headers or {})
        response = with_connection.getresponse()
        return response.status, dict((k.lower(), v) for k, v in response.getheaders()), response.read().decode()
    finally:
        with_connection.close()


def main():
    ky = Path(sys.argv[1]).resolve()
    template = Path(__file__).resolve().parents[2] / "templates/backend"
    with tempfile.TemporaryDirectory() as directory:
        project = Path(directory) / "backend"
        shutil.copytree(template, project)
        port = free_port()
        manifest = project / "kyna.toml"
        manifest.write_text(manifest.read_text().replace("port = 3000", f"port = {port}"))
        routes = project / "src/routes/index.kyna"
        public = project / "public"
        public.mkdir()
        (public / "index.html").write_text("<h1>Hello</h1>")
        (public / "styles.css").write_text("body{}")
        (public / "app.js").write_text("console.log(42)")
        (public / ".env").write_text("hidden")
        (project / "outside.txt").write_text("private")
        if os.name != "nt":
            (public / "link").symlink_to(project / "outside.txt")
        png = bytes(range(256)) * 320
        (public / "image.png").write_bytes(png)
        registrations = '''
    app.post("/teams/:team/users/:user", echo);
    app.get("/redirect", goHome);
    app.get("/fail", broken);
    app.get("/cookies", cookies);
    app.mount("/assets", "public");
'''
        routes.write_text(routes.read_text().replace("# ky:routes", registrations) + '''
fn cookies(req: any): any {
    return http.response("ok", {headers: {"Set-Cookie": ["sid=one; Path=/; HttpOnly", "theme=night; SameSite=Lax"]}});
}
fn echo(req: any): any {
    return http.json({params: req.params, query: req.query, body: req.json()}, 201);
}
fn goHome(req: any): any { return http.redirect("/"); }
fn broken(req: any): any { error("test handler failure"); return null; }
''')
        middleware = project / "src/middleware/request_logger.kyna"
        middleware.write_text(middleware.read_text().replace("return null;", '''
    if (request.path == "/blocked") {
        return http.response("blocked", {status: 403, headers: {"X-Kyna": "middleware"}});
    }
    return null;'''))
        server = subprocess.Popen([ky, "serve", "--quiet"], cwd=project,
                                  stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        try:
            # The first release build includes Rust HTTP and database dependencies.
            deadline = time.monotonic() + 300
            while time.monotonic() < deadline:
                if server.poll() is not None:
                    raise AssertionError(f"server exited: {server.stderr.read()}")
                try:
                    status, headers, body = request(port, "GET", "/health")
                    break
                except OSError:
                    time.sleep(.1)
            else:
                raise AssertionError("server did not start")
            assert status == 200 and json.loads(body) == {"status": "ok"}
            assert headers["content-type"] == "application/json; charset=utf-8"
            for name, mime, text in [("", "text/html", "<h1>Hello</h1>"),
                                     ("styles.css", "text/css", "body{}"),
                                     ("app.js", "text/javascript", "console.log(42)")]:
                code, headers, body = request(port, "GET", "/assets/" + name)
                assert (code, body) == (200, text), (code, body)
                assert headers["content-type"].startswith(mime)
            for path in ["/assets/.env", "/assets/link", "/outside.txt", "/assets/missing"]:
                assert request(port, "GET", path)[0] == 404
            for method in ("GET", "HEAD"):
                conn = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
                try:
                    conn.request(method, "/assets/image.png")
                    res = conn.getresponse()
                    assert res.status == 200 and res.getheader("Content-Type") == "image/png"
                    assert int(res.getheader("Content-Length")) == len(png)
                    assert res.read() == (png if method == "GET" else b"")
                finally:
                    conn.close()
            connection = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
            try:
                connection.request("GET", "/cookies")
                response = connection.getresponse()
                assert response.headers.get_all("Set-Cookie") == [
                    "sid=one; Path=/; HttpOnly", "theme=night; SameSite=Lax"]
                assert response.read() == b"ok"
            finally:
                connection.close()
            status, _, body = request(port, "GET", "/")
            assert status == 200 and json.loads(body)["status"] == "ready"
            status, _, body = request(port, "POST", "/teams/qa/users/Rust%20Dev?q=web+tools", '{"id":42}')
            assert status == 201 and json.loads(body) == {
                "params": {"team": "qa", "user": "Rust Dev"}, "query": {"q": "web tools"}, "body": {"id": 42}}
            status, headers, body = request(port, "GET", "/blocked")
            assert (status, headers["x-kyna"], body) == (403, "middleware", "blocked")
            status, headers, _ = request(port, "GET", "/redirect")
            assert status == 302 and headers["location"] == "/"
            assert request(port, "GET", "/absent")[::2] == (404, "not found")
            assert request(port, "GET", "/fail")[::2] == (500, "internal server error")
            # The server rejects the declared size before reading the body.
            # Sending it anyway races the socket closing on an early 413.
            oversized = {"Content-Length": str(1024 * 1024 + 1), "Expect": "100-continue"}
            assert request(port, "POST", "/teams/qa/users/large", headers=oversized)[0] == 413
        finally:
            if server.poll() is None:
                if os.name == "nt":
                    server.terminate()
                else:
                    server.send_signal(signal.SIGINT)
                server.wait(timeout=10)
        if os.name != "nt":
            assert server.returncode == 130, server.returncode
    print("Compiled backend HTTP checks passed")


if __name__ == "__main__":
    main()
