"""Compare buffered HTTP text proxies on loopback. Run with Python 3 on Unix."""
import argparse
import hashlib
import http.client
import http.server
import json
import shlex
import sys
import os
from pathlib import Path
import platform
import resource
import socket
import subprocess
import tempfile
import threading
import time

from workload import load, probe

HERE = Path(__file__).resolve().parent


class Upstream(http.server.ThreadingHTTPServer):
    accepted = 0
    gates = None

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
        if self.server.gates is not None:
            self.server.gates.hold()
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


def trial(command, upstream, count, clients, path):
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
    env = dict(os.environ, KYNA_SERVER_PORT=str(port),
               UPSTREAM=f"http://127.0.0.1:{upstream.server_port}/plain")
    start_cpu = cpu()
    proc = subprocess.Popen([command], env=env, stdout=subprocess.DEVNULL)

    def get(path, expected):
        sent = time.perf_counter()
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        try:
            conn.request("GET", path, headers={"Connection": "close"})
            response = conn.getresponse()
            if response.status != 200 or response.read() != expected:
                raise RuntimeError(f"Invalid response from {command} at {path}")
        finally:
            conn.close()
        return time.perf_counter() - sent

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
        if path == "gated":
            result = probe(upstream, get)
        else:
            result = load(get, path, upstream.plain_body, clients, count, upstream)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    return dict(**result, process_cpu_ms=1000*(cpu()-start_cpu))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def checkout():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=HERE, text=True).strip()
    return dict(revision=git("rev-parse", "HEAD"), dirty=bool(git("status", "--porcelain")))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--baseline", type=Path, help="optional prior ky for paired Kyna trials")
    parser.add_argument("--rounds", type=int, choices=[1, 6], default=6)
    parser.add_argument("--workers", type=int, choices=[3], help="three isolated Kyna workers")
    args = parser.parse_args()
    cli = args.cli.resolve()
    state = checkout()
    build = ["cargo", "build", "--locked", "-p", "ky", "--bin", "ky", "--message-format=json"]
    artifacts = subprocess.check_output(build, cwd=HERE.parents[2], text=True)
    built = next(Path(a["executable"]) for a in map(json.loads, artifacts.splitlines())
                 if a.get("executable") and a["target"]["name"] == "ky")
    if not built.samefile(cli):
        parser.error("supply the workspace debug CLI just built by Cargo")
    report = dict(platform=platform.platform(), **state, cli_sha256=digest(cli),
                  command=shlex.join(["python3", *sys.argv]), profile="cargo dev CLI, ky build default native",
                  versions=[subprocess.check_output(cmd, text=True).strip()
                            for cmd in (["rustc", "-Vv"], ["go", "version"])],
                  build_env={k:v for k,v in os.environ.items() if k in
                             ("CARGO_PROFILE_DEV_DEBUG", "CARGO_INCREMENTAL", "CARGO_BUILD_JOBS")},
                  runs=[], gates={})
    with tempfile.TemporaryDirectory() as tmp, Upstream(("127.0.0.1", 0), Handler) as upstream:
        upstream.accepted = 0
        threading.Thread(target=upstream.serve_forever, daemon=True).start()
        commands = dict(Kyna=Path(tmp)/"kyna", Rust=Path(os.environ.get(
            "CARGO_TARGET_DIR", Path(tmp)/"target")).resolve()/"release/http-comparison",
                        Go=Path(tmp)/"go-proxy")
        setup = "fn setup(app:any):void {" if args.workers else ""
        listen = f"}} app.listenWorkers({args.workers}, setup);" if args.workers else "app.listen();"
        source = f'''const app = http.server();
fn health(req: any): any {{ return "ready"; }}
fn plain(req: any): any {{ return fetch("http://127.0.0.1:{upstream.server_port}/plain").text(); }}
{setup}
var payload = "xx";
for (var i = 0; i < 16; i = i+1) {{ payload = payload + payload; }}
fn large(req: any): any {{ return payload; }}
fn small(req: any): any {{ return "xx"; }}
app.get("/small", small);
app.get("/large", large);
app.get("/health", health);
app.get("/plain", plain);
{listen}
'''
        report["kyna_workers"] = args.workers or 1
        report["source"] = source
        if args.baseline:
            commands = dict(Kyna=commands["Kyna"], Baseline=Path(tmp)/"baseline")
            report["baseline_cli_sha256"] = digest(args.baseline)
            subprocess.run([args.baseline, "build", "-", "-o", commands["Baseline"]],
                           input=source, text=True, check=True)
        else:
            subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path",
                            HERE/"rust/Cargo.toml", "--target-dir", commands["Rust"].parents[1]], check=True)
            subprocess.run(["go", "build", "-o", commands["Go"], HERE/"main.go"], check=True)
        subprocess.run([cli, "build", "-", "-o", commands["Kyna"]], input=source, text=True, check=True)
        report["binaries"] = {name:digest(path) for name,path in commands.items()}
        names = list(commands)
        upstream.plain_body = b"xx"
        for name in names:
            report["gates"][name] = trial(commands[name], upstream, 0, 3, "gated")
        if args.workers and not report["gates"]["Kyna"]["health_before_release"]:
            raise RuntimeError("worker health request failed during stalled fetch")
        for size, count in [(2, 1000), (131072, 256)]:
            upstream.plain_body = b"x"*size
            for clients in (1, 3):
                requests = count - count % clients
                for path in ("/small" if size == 2 else "/large", "/plain"):
                    for index in range(args.rounds):
                        offset = index % len(names)
                        order = names[offset:] + names[:offset]
                        if len(names) == 3 and index >= 3:
                            order.reverse()
                        for name in order:
                            report["runs"].append(dict(language=name, size=size, requests=requests,
                                round=index+1, clients=clients, path=path,
                                **trial(commands[name], upstream, requests, clients, path)))
        upstream.shutdown()
    if checkout() != state:
        raise RuntimeError("checkout changed while benchmarking")
    args.output.write_text(json.dumps(report, indent=2)+"\n")


if __name__ == "__main__":
    main()
