"""Exercise response closures and route parameters across automatic collections."""
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/benchmark/http_compare"))
from compare import Handler, Upstream, trial


def main(cli):
    with tempfile.TemporaryDirectory() as tmp, Upstream(("127.0.0.1", 0), Handler) as server:
        server.plain_body = b"ok"
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            source = '''const app = http.server();
fn health(req: any): any { return "ready"; }
var runs = 0;
fn plain(req: any): any {
    if (req.params.name != "plain") { return "wrong route"; }
    runs = runs + 1;
    # Vary the allocation offset so collections hit different construction phases.
    loop (var i = 0; i < runs % 17; i = i + 1) {
        const shift = {name: req.params.name};
        if (shift.name != "plain") { return "bad parameter"; }
    }
    if (runs == 4096) { print(gcStats()); }
    const response = fetch("http://127.0.0.1:PORT/plain");
    if (response.status != 200) { return "bad status"; }
    return response.text();
}
app.get("/health", health);
app.get("/:name", plain);
app.listen();
'''.replace("PORT", str(server.server_port))
            binary = Path(tmp) / "proxy"
            subprocess.run([cli, "build", "-", "-o", binary], input=source, text=True, check=True)
            trial(binary, server, 4096, clients=1, path="/plain")
        finally:
            server.shutdown()


if __name__ == "__main__":
    main(sys.argv[1])
