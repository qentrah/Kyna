"""Compare buffered HTTP text proxies on loopback. Run with Python 3 on Unix."""
import argparse
import hashlib
import http.client
import http.server
import json
import math
import os
from pathlib import Path
import platform
import resource
import socket
import subprocess
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent


class Upstream(http.server.ThreadingHTTPServer):
    accepted = 0

    def get_request(self):
        connection, address = super().get_request()
        connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.accepted += 1
        return connection, address


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        if self.path != "/plain":
            self.send_error(404)
            return
        body = self.server.plain_body
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Set-Cookie", "session=private")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


def cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def trial(command, upstream, count):
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
    env = dict(os.environ, KYNA_SERVER_PORT=str(port),
               UPSTREAM=f"http://127.0.0.1:{upstream.server_port}/plain")
    start_cpu = cpu()
    proc = subprocess.Popen([command], env=env, stdout=subprocess.DEVNULL)

    def get(path, expected):
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        try:
            conn.request("GET", path, headers={"Connection": "close"})
            response = conn.getresponse()
            if response.status != 200 or response.read() != expected:
                raise RuntimeError(f"Invalid response from {command} at {path}")
        finally:
            conn.close()

    try:
        for _ in range(500):
            if proc.poll() is not None:
                raise RuntimeError(f"{command} exited during startup")
            try:
                get("/health", b"ready")
                break
            except ConnectionRefusedError:
                time.sleep(0.01)
        else:
            raise TimeoutError("startup")
        for _ in range(20):
            get("/plain", upstream.plain_body)
        connections = upstream.accepted
        samples = []
        start = time.perf_counter()
        for _ in range(count):
            sent = time.perf_counter()
            get("/plain", upstream.plain_body)
            samples.append(time.perf_counter() - sent)
        elapsed = time.perf_counter() - start
        if upstream.accepted != connections:
            raise RuntimeError("Upstream connection was not reused")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    return dict(rps=count / elapsed, p95_ms=1000 * sorted(samples)[math.ceil(.95*count)-1],
                process_cpu_ms=1000*(cpu()-start_cpu))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    cli = args.cli.resolve()
    report = dict(platform=platform.platform(), revision=subprocess.check_output(
        ["git", "rev-parse", "HEAD"], text=True).strip(),
        cli_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),
        versions=[subprocess.check_output(cmd, text=True).strip()
                  for cmd in (["rustc", "-V"], ["go", "version"])], runs=[])
    with tempfile.TemporaryDirectory() as tmp, Upstream(("127.0.0.1", 0), Handler) as upstream:
        upstream.accepted = 0
        threading.Thread(target=upstream.serve_forever, daemon=True).start()
        commands = dict(Kyna=Path(tmp)/"kyna", Rust=Path(os.environ.get(
            "CARGO_TARGET_DIR", Path(tmp)/"target")).resolve()/"release/http-comparison",
                        Go=Path(tmp)/"go-proxy")
        source = f'''const app = http.server();
fn health(req: any): any {{ return "ready"; }}
fn plain(req: any): any {{ return fetch("http://127.0.0.1:{upstream.server_port}/plain").text(); }}
app.get("/health", health);
app.get("/plain", plain);
app.listen();
'''
        subprocess.run([cli, "build", "-", "-o", commands["Kyna"]], input=source, text=True, check=True)
        subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path",
                        HERE/"rust/Cargo.toml", "--target-dir", commands["Rust"].parents[1]], check=True)
        subprocess.run(["go", "build", "-o", commands["Go"], HERE/"main.go"], check=True)
        names = list(commands)
        for size, count in [(2, 1000), (131072, 256)]:
            upstream.plain_body = b"x"*size
            for index in range(6):
                order = names[index%3:] + names[:index%3]
                if index >= 3:
                    order = order[::-1]
                for name in order:
                    report["runs"].append(dict(language=name, size=size, requests=count, round=index+1,
                                               **trial(commands[name], upstream, count)))
        upstream.shutdown()
    args.output.write_text(json.dumps(report, indent=2)+"\n")


if __name__ == "__main__":
    main()
