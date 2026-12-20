"""Check actual TCP reuse, independently configured requests and header isolation."""
import argparse
import hashlib
import platform
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import socket
import statistics
import subprocess
import tempfile
import threading
import time


class Upstream(ThreadingHTTPServer):
    accepts = 0
    requests = 0

    def get_request(self):
        client, address = super().get_request()
        client.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.accepts += 1
        return client, address


class Reply(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.server.requests += 1
        initial = self.path == "/initial"
        expected = "test-only" if initial else None
        clean = self.headers.get("Authorization") == expected and "Cookie" not in self.headers
        self.send_response(404 if self.path == "/missing" else (200 if clean else 400))
        if initial:
            self.send_header("Set-Cookie", "unused=one")
        self.send_header("Content-Length", "2")
        self.end_headers()
        self.wfile.write(b"ok")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("ky", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, Upstream(("127.0.0.1", 0), Reply) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}"
        source = Path(tmp) / "fetch.ky"
        # The direct text path must evaluate the URL once and read non-2xx bodies.
        source.write_text("""
var calls = 0;
fn address(): str { calls = calls + 1; return "URL/missing"; }
print(fetch(address()).text());
print(calls);
fn custom(): str { return "custom"; }
const saved = fetch("URL/next");
saved.text = custom;
print(saved.text());
try { print(fetch("invalid://scheme").text()); } catch(e) { print(e.code); }
""".replace("URL", url))
        probe = subprocess.check_output([args.ky.resolve(), "run", source], text=True, timeout=120)
        if probe.splitlines() != ["ok", "1", "custom", "KNET2001"]:
            raise RuntimeError(probe)
        source.write_text('''
const first = fetch("URL/initial", {headers: {"Authorization": "test-only"}, timeout: 3000});
if (first.status != 200) { error("initial request failed"); }
loop (var i = 1; i < 64; i = i + 1) {
    const response = fetch("URL/next", {timeout: 2000});
    if (response.status != 200 || response.text() != "ok") { error("request isolation failed"); }
}
print("ok");
'''.replace("URL", url))
        binaries = {}
        identity = {}
        for label, ky in [("current", args.ky), ("baseline", args.baseline)]:
            if ky:
                binaries[label] = Path(tmp) / label
                # Cargo's path dependencies use identical package names across
                # compilers. Never let a baseline link the candidate's artifacts.
                env = os.environ.copy()
                if label == "baseline":
                    env["CARGO_TARGET_DIR"] = str(Path(tmp) / "baseline-target")
                subprocess.run([ky.resolve(), "build", source, "-o", binaries[label]],
                               env=env, check=True)
                identity[label] = {
                    "compiler_sha256": hashlib.sha256(ky.read_bytes()).hexdigest(),
                    "executable_sha256": hashlib.sha256(binaries[label].read_bytes()).hexdigest(),
                }
        # Rebuild the same service, then edit it. The original staged executable
        # must stay independent of both the shared cache and the new output.
        rebuilt = Path(tmp) / "rebuilt"
        command = [args.ky.resolve(), "build", source, "-o", rebuilt]
        subprocess.run(command, check=True)
        if subprocess.check_output([rebuilt], timeout=15).strip() != b"ok":
            raise RuntimeError("unchanged service rebuild failed")
        source.write_text(source.read_text().replace('print("ok");', 'print("edited");'))
        subprocess.run(command, check=True)
        if subprocess.check_output([rebuilt], timeout=15).strip() != b"edited":
            raise RuntimeError("stale service after editing the source")
        results = {k: {"samples_ms": [], "connections": []} for k in binaries}
        for i in range(9 if args.baseline else 2):
            for label in list(binaries)[::(-1 if i % 2 else 1)]:
                start_count = server.accepts
                start_requests = server.requests
                start = time.perf_counter_ns()
                reply = subprocess.check_output([binaries[label]], timeout=15)
                ms = (time.perf_counter_ns() - start) / 1e6
                connections = server.accepts - start_count
                if server.requests - start_requests != 64:
                    raise RuntimeError(f"{label}: expected 64 requests")
                if reply.strip() != b"ok" or (label == "current" and connections != 1):
                    raise RuntimeError(f"{label}: {connections} connections, output {reply!r}")
                if i:
                    results[label]["samples_ms"].append(ms)
                    results[label]["connections"].append(connections)
        server.shutdown()
        for row in results.values():
            row["median_ms"] = statistics.median(row["samples_ms"])
            row["requests_per_second"] = 64000 / row["median_ms"]
        root = Path(__file__).resolve().parents[2]
        report = json.dumps({
            "schema": "outbound-http/v1", "requests": 64, "warmups": 1, "results": results,
            "identity": identity, "platform": platform.platform(),
            "checkout_revision": subprocess.check_output(["git","rev-parse","HEAD"], cwd=root, text=True).strip(),
            "dirty": bool(subprocess.check_output(["git","status","--porcelain"], cwd=root)),
            "build": "ky build fetch.ky -o app",
            "fixture_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        }, indent=2)
        if args.output:
            args.output.write_text(report + "\n")
        print(report)


if __name__ == "__main__":
    main()
