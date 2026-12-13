"""Native worker isolation, streaming middleware and startup diagnostics."""
from pathlib import Path
import http.client
import socket
from contextlib import ExitStack
import subprocess
import sys
import tempfile
import threading

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/benchmark/http_compare"))
from scheduling import Slow, ThreadingHTTPServer, blocked, read, request, running


def build(source):
    subprocess.run([sys.argv[1], "build", "-", "-o", binary], input=source, text=True, check=True)


with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Slow) as upstream:
    binary = Path(tmp) / "workers"
    upstream.entered = threading.Event()
    upstream.release = threading.Event()
    build(f'''
const app=http.server({{port:0,streamBody:true}});
fn setup(router:any):void {{
    var calls=0;
    var phase=0;
    fn first(req:any):any {{ calls=calls+1; phase=1; return null; }}
    fn second(req:any):any {{ phase=phase+1; return null; }}
    fn slow(req:any):any {{ return fetch("http://127.0.0.1:{upstream.server_port}/").text(); }}
    fn health(req:any):any {{ return json.stringify([calls,phase,len(req.read(1))]); }}
    router.use(first);
    router.use(second);
    router.get("/slow",slow);
    router.get("/health",health);
}}
app.listenWorkers(2,setup);
''')
    threading.Thread(target=upstream.serve_forever, daemon=True).start()
    try:
        with running(binary, upstream) as (_, port), blocked(port, upstream) as slow:
            for expected in (b"[1,2,0]", b"[2,2,0]"):
                with request(port, "health") as client:
                    read(client, expected)
            upstream.release.set()
            read(slow, b"ok")
    finally:
        upstream.shutdown()

    build('''
const app=http.server({port:0,streamBody:true});
fn setup(router:any):void {
    fn summary(req:any):any {
        const first=req.read(1);
        const rest=req.readSummary();
        return json.stringify([first,rest.bytes,rest.checksum,req.readSummary().bytes]);
    }
    fn health(req:any):any { return "ok"; }
    router.get("/health",health);
    router.post("/summary",summary);
}
app.listenWorkers(1,setup);
''')
    with running(binary, upstream) as (_, port), ExitStack() as sockets:
        client = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
        sockets.callback(client.close)
        client.request("POST", "/summary", bytes(range(256)) * 4096)
        original = client.sock
        if client.getresponse().read() != b"[[0],1048575,133693440,0]":
            raise RuntimeError("unexpected bulk summary")
        client.request("GET", "/health")
        if client.getresponse().read() != b"ok" or client.sock is not original:
            raise RuntimeError("streaming connection did not survive reuse")
        # Fill all remaining idle slots. A new peer must survive until one is freed.
        for _ in range(255):
            peer = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
            sockets.callback(peer.close)
            peer.request("GET", "/health")
            if peer.getresponse().read() != b"ok" or peer.sock is None:
                raise RuntimeError("worker did not retain an idle connection")
        pending = sockets.enter_context(socket.create_connection(("127.0.0.1", port), timeout=5))
        client.request("GET", "/health")
        if client.getresponse().read() != b"ok" or client.sock is not original:
            raise RuntimeError("full worker stopped serving existing connections")
        pending.sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        client.close()
        read(pending, b"ok")

    build('''
const app=http.server({port:0});
fn setup(router:any):void {
    fn echo(req:any):any { return http.response(req.body); }
    router.post("/echo",echo);
}
app.listenWorkers(2,setup);
''')
    with running(binary, upstream) as (_, port), socket.create_connection(("127.0.0.1", port), timeout=5) as peer:
        payload = b"kyna" * 16384
        peer.sendall(b"POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 65536\r\n\r\n" + payload
                     + b"POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
        with peer.makefile("rb") as responses:
            for expected in (payload, b"ok"):
                if not responses.readline().startswith(b"HTTP/1.1 200 "):
                    raise RuntimeError("expected a successful pipelined response")
                while (header := responses.readline()) != b"\r\n":
                    if not header:
                        raise RuntimeError("truncated headers")
                if responses.read(len(expected)) != expected:
                    raise RuntimeError("pipelined payload was not preserved")
            if responses.read(1):
                raise RuntimeError("expected connection close")

    build('''
const app=http.server({port:0});
fn empty(router:any):void {}
fn broken(router:any):void { throw "startup failed"; }
fn health(req:any):any { return "ok"; }
try { app.listenWorkers(0,empty); } catch(e) { print(e.code); }
try { app.listenWorkers(33,empty); } catch(e) { print(e.code); }
try { app.listenWorkers(2,empty); } catch(e) { print(e.code); }
try { app.listenWorkers(2,broken); } catch(e) { print(e.code); }
app.get("/",health);
try { app.listenWorkers(2,empty); } catch(e) { print(e.code); }
''')
    result = subprocess.run([binary], capture_output=True, text=True, timeout=10, check=True)
    if result.stdout.splitlines() != ["KHTTP1109", "KHTTP1109", "KHTTP1110", "KHTTP1110", "KHTTP1109"]:
        raise RuntimeError(result)

# Interactive functions are session-bound and cannot safely cross threads.
interactive = subprocess.run(
    [sys.argv[1], "repl"], capture_output=True, text=True, timeout=10, check=True,
    input="fn setup(router:any):void {}\nconst app=http.server({port:0});\napp.listenWorkers(2,setup);\n",
)
if "KHTTP1109" not in interactive.stderr:
    raise RuntimeError(interactive)
