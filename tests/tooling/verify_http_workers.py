"""Native worker isolation, streaming middleware and startup diagnostics."""
from pathlib import Path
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
