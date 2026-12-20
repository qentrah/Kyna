"""POSIX loopback control for a serial Kyna server with bounded client concurrency."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.client
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import os
from pathlib import Path
import platform
import socket
import statistics
import subprocess
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


class Origin(ThreadingHTTPServer):
    accepts = 0

    def get_request(self):
        client, addr = super().get_request()
        self.accepts += 1
        return client, addr


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/wait":
            self.server.arrived.set()
            if not self.server.release.wait(timeout=5):
                raise TimeoutError("origin gate")
        data = self.server.payload
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def request(port, route, expected):
    start = time.perf_counter_ns()
    client = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        client.request("GET", route)
        response = client.getresponse()
        if response.status != 200 or response.read() != expected:
            raise ValueError(f"wrong response from {route}")
    finally:
        client.close()
    return (time.perf_counter_ns() - start) / 1e6


def case(binary, origin, size, route, clients):
    origin.payload = b"x" * size
    origin.arrived = threading.Event()
    origin.release = threading.Event()
    (binary.parent / "payload.txt").write_bytes(origin.payload)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(os.environ, KYNA_SERVER_PORT=str(port), KYNA_SERVER_HOST="127.0.0.1",
               KYNA_BENCH_ORIGIN=f"http://127.0.0.1:{origin.server_port}")
    server = subprocess.Popen([binary], cwd=binary.parent, env=env)
    accepts = origin.accepts
    try:
        deadline = time.monotonic() + 15
        while True:
            if server.poll() is not None or time.monotonic() > deadline:
                raise RuntimeError("proxy did not start")
            try:
                request(port, "/health", b"ok")
                break
            except ConnectionRefusedError:
                time.sleep(.01)
        with ThreadPoolExecutor(max_workers=max(2, clients)) as pool:
            if route == "/wait":
                pending = pool.submit(request, port, route, origin.payload)
                if not origin.arrived.wait(timeout=3):
                    raise TimeoutError("slow request not observed")
                health = pool.submit(request, port, "/health", b"ok")
                time.sleep(.1)
                early = health.done()
                origin.release.set()
                result = {"health_before_release": early, "health_ms": health.result(),
                          "slow_ms": pending.result(), "hold_ms": 100}
            else:
                for _ in range(3):
                    request(port, route, origin.payload)
                def worker(_):
                    return [request(port, route, origin.payload) for _ in range(300 // clients)]
                start = time.perf_counter()
                samples = sorted(t for group in pool.map(worker, range(clients)) for t in group)
                elapsed = time.perf_counter() - start
                result = {"requests_s": len(samples) / elapsed, "count": len(samples),
                          "median_ms": statistics.median(samples),
                          "p95_ms": samples[math.ceil(.95 * len(samples)) - 1]}
        result["upstream_connections"] = origin.accepts - accepts
        if result["upstream_connections"] != int(route != "/local"):
            raise ValueError("unexpected upstream connection count")
    finally:
        origin.release.set()
        if server.poll() is None:
            server.terminate()
            _, status, usage = os.wait4(server.pid, 0)
            server.returncode = os.waitstatus_to_exitcode(status)
        else:
            raise RuntimeError(f"server exited unexpectedly: {server.returncode}")
    result["process_cpu_ms"] = 1000 * (usage.ru_utime + usage.ru_stime)
    return dict(route=route, clients=clients, bytes=size, **result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    source = HERE / "proxy.ky"
    with tempfile.TemporaryDirectory() as directory, Origin(("127.0.0.1", 0), Handler) as origin:
        binary = Path(directory) / "app"
        subprocess.run([args.ky.resolve(), "build", source, "-o", binary], check=True)
        threading.Thread(target=origin.serve_forever, daemon=True).start()
        try:
            rows = [case(binary, origin, size, route, clients)
                    for size in (2, 131072) for clients in (1, 4) for route in ("/local", "/proxy")]
            rows.append(case(binary, origin, 2, "/wait", 2))
        finally:
            origin.shutdown()
        data = {"schema": "proxy/v1", "platform": platform.platform(), "warmups": 3,
                "samples": rows, "sha256": {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in [Path(__file__), source, args.ky, binary]},
                "checkout": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT))}
        args.output.write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()
