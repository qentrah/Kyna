"""Measure queueing behind one stalled fetch and shutdown with a pending request."""
from contextlib import contextmanager
from http.client import HTTPResponse, RemoteDisconnected
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import queue
import select
import socket
import subprocess
import tempfile
import threading
import time


class Slow(BaseHTTPRequestHandler):
    def do_GET(self):
        self.server.entered.set()
        if not self.server.release.wait(5):
            raise TimeoutError("test did not release upstream")
        try:
            self.send_response(200)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")
        except (ConnectionResetError, BrokenPipeError):
            pass  # The shutdown probe intentionally closes the process.

    def log_message(self, *args):
        pass


@contextmanager
def running(binary, upstream):
    upstream.entered.clear()
    upstream.release.clear()
    env = {k: v for k, v in os.environ.items() if k not in ("KYNA_SERVER_PORT", "KYNA_SERVER_HOST")}
    with subprocess.Popen([binary], env=env, stderr=subprocess.PIPE, text=True) as proc:
        try:
            ready = queue.Queue()
            threading.Thread(target=lambda: ready.put(proc.stderr.readline()), daemon=True).start()
            line = ready.get(timeout=10)
            if not line.startswith("Listening on http://127.0.0.1:"):
                raise RuntimeError(line)
            yield proc, int(line.rsplit(":", 1)[1])
        finally:
            upstream.release.set()
            if proc.poll() is None:
                proc.kill()


def request(port, path):
    client = socket.create_connection(("127.0.0.1", port), timeout=5)
    client.sendall(f"GET /{path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".encode())
    return client


def read(client, expected):
    with HTTPResponse(client) as response:
        response.begin()
        if response.status != 200 or response.read() != expected:
            raise RuntimeError("unexpected reply")


def blocked(port, upstream):
    client = request(port, "slow")
    if not upstream.entered.wait(3):
        client.close()
        raise TimeoutError("slow handler never entered")
    return client


def probe(binary, upstream, pending, workers):
    with running(binary, upstream) as (_, port), blocked(port, upstream) as slow:
        clients = []
        try:
            for _ in range(pending):
                clients.append(request(port, "health"))
            start = time.perf_counter_ns()
            time.sleep(0.1)
            early = sum(bool(s.recv(1, socket.MSG_PEEK)) for s in
                        select.select(clients, [], [], 0)[0])
            release = time.perf_counter_ns()
            upstream.release.set()
            read(slow, b"ok")
            for client in clients:
                read(client, b"ready")
            end = time.perf_counter_ns()
            if workers and not early:
                raise RuntimeError("health requests blocked behind a single stalled handler")
            return dict(pending=pending, repliesStartedBeforeRelease=early,
                        holdNs=release-start, drainNs=end-release)
        finally:
            for client in clients:
                client.close()


def shutdown(binary, upstream):
    with running(binary, upstream) as (proc, port), blocked(port, upstream) as slow, request(port, "health") as health:
        start = time.perf_counter_ns()
        proc.terminate()
        code = proc.wait(timeout=3)
        elapsed = time.perf_counter_ns() - start
        outcomes = []
        for client, expected in ((slow, b"ok"), (health, b"ready")):
            try:
                read(client, expected)
                outcomes.append("complete")
            except (ConnectionResetError, RemoteDisconnected):
                outcomes.append("disconnected")
        return dict(exitCode=code, terminationNs=elapsed, slowAndHealth=outcomes)


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli")
    parser.add_argument("--workers", type=int, choices=range(2, 33))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Slow) as upstream:
        upstream.entered = threading.Event()
        upstream.release = threading.Event()
        binary = Path(tmp) / "app"
        setup = "fn setup(app:any):void {" if args.workers else ""
        listen = f"}} app.listenWorkers({args.workers}, setup);" if args.workers else "app.listen();"
        source = f'''const app=http.server({{port:0}});
fn health(req:any):any {{ return "ready"; }}
fn slow(req:any):any {{ return fetch("http://127.0.0.1:{upstream.server_port}/").text(); }}
{setup}
app.get("/slow",slow);
app.get("/health",health);
{listen}'''
        subprocess.run([args.cli, "build", "-", "-o", binary], input=source, text=True, check=True)
        threading.Thread(target=upstream.serve_forever, daemon=True).start()
        try:
            print(json.dumps(dict(workers=args.workers, runs=[probe(binary, upstream, n, args.workers) for n in (1,4,16) for _ in range(3)],
                                  shutdown=shutdown(binary, upstream)), indent=2))
        finally:
            upstream.shutdown()


if __name__ == "__main__":
    main()
