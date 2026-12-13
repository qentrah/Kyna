"""Run both revisions against the same fixtures and independent oracles."""
import json
import os
from pathlib import Path
import subprocess
import sys

BENCH = Path(__file__).resolve().parents[1]
ROOT = BENCH.parents[1]
sys.path.insert(0, str(BENCH))
import run_benchmark as cli
import compare_cpp as native
from local import run as local


def pairs(rounds):
    for i in range(-1, rounds):
        for version in (1, 0) if i % 2 else (0, 1):
            yield i, version


def command(*args):
    subprocess.run(args, check=True, cwd=ROOT, timeout=900)


def programs(bins, tmp, record):
    for source in sorted(local.PROGRAMS.glob("*.kyna")):
        print("CLI", source.stem, flush=True)
        rust = source.with_suffix(".rs")
        if rust.exists():
            reference = cli.compile_rust(rust, "rustc", tmp)
            expected = cli.run_once(str(reference), rust, tmp)
        else:
            expected = cli.expected_output(source)
        for mode in ("check", "build + run"):
            for run, v in pairs(6):
                data = cli.measure(str(bins[v]), source, 1, ROOT, 0, False, mode == "check", expected)
                if run >= 0:
                    record(mode, source.stem, v, data["wall_seconds"][0] * 1e9)
                    rss = data["peak_rss_bytes"][0]
                    if rss:
                        record(mode + " RSS", source.stem, v, rss, "bytes")


def sessions(bins, tmp, record):
    for suite in sorted(local.ALL):
        print("Session", suite, flush=True)
        for run, v in pairs(8):
            folder = tmp / str(v)
            folder.mkdir(exist_ok=True)
            for key, value in local.measure(bins[v], suite, folder).items():
                if run >= 0:
                    record("phases", key, v, value)


def executables(bins, tmp, record):
    cases = [(name, name, ["1000000"] if name == "prime_limit" else [], value)
             for name, value in native.EXPECTED.items()]
    cases += [(f"actors {actors}", "game_sim", [str(actors), str(ticks)], value)
              for actors, ticks, value in native.GAME_CASES]
    cases.extend([
        ("spectral 100", "spectral_norm", ["100"], "1.274219991"),
        ("spectral 5500", "spectral_norm", ["5500"], "1.274224153"),
        ("nbody 1000", "nbody", ["1000"], "-0.169075164\n-0.169087605"),
        ("nbody 5000000", "nbody", ["5000000"], "-0.169075164\n-0.169083134"),
        ("fannkuch 7", "fannkuch_redux", ["7"], "228\nPfannkuchen(7) = 16"),
        ("fannkuch 10", "fannkuch_redux", ["10"], "73196\nPfannkuchen(10) = 38"),
    ])
    built = {}
    for name, stem, args, expected in cases:
        print("Native", name, flush=True)
        if stem not in built:
            source = local.PROGRAMS / (stem + ".kyna")
            if not source.exists():
                source = local.PROGRAMS / "native" / (stem + ".ky")
            if not source.exists():
                source = local.PROGRAMS / "published" / (stem + ".ky")
            built[stem] = {str(v): tmp / f"{stem}-{v}" for v in range(2)}
            for v, binary in built[stem].items():
                command(bins[int(v)], "build", source, "-o", binary)
        data = native.measure(built[stem], args, expected, 6, os.environ, timeout=120, warmups=1)
        for v, values in data["samples_ms"].items():
            for ms in values:
                record("native", name, int(v), ms * 1e6)


def specialized(bins, tmp, record):
    for name in ("text", "collections"):
        output = tmp / (name + ".json")
        command(sys.executable, BENCH / f"compare_{name}.py", *bins, "--output", output)
        for key, pair in json.loads(output.read_text())["samples_ns"].items():
            for v, label in enumerate(("before", "after")):
                for sample in pair[label]:
                    record(name, key, v, sample)
    data = json.loads(subprocess.check_output(["node", BENCH / "typed_arrays/compare.mjs", *bins]))
    for name, item in data["samples"].items():
        for v, values in enumerate(item["samples"]):
            for sample in values:
                record("arrays", name, v, sample)
    modules = [tmp / f"grid-{v}.wasm" for v in range(2)]
    for ky, path in zip(bins, modules):
        command(ky, "build", BENCH / "waves/grid.ky", "--target", "wasm32-unknown-unknown",
                "--export", "reset", "--export", "step", "--export", "height",
                "--export", "velocity", "-o", path)
    data = json.loads(subprocess.check_output(["node", BENCH / "waves/compare.mjs", *modules]))
    for v, label in enumerate(("before", "after")):
        for sample in data[label]["ns"]:
            record("Wasm", "wave grid", v, sample)


def hosts(bins, tmp, record):
    from geometry.compare import sample
    from http_compare.response import compare
    from statistics import median

    for name in ("response", "direct"):
        paths = [tmp / f"{name}-{v}" for v in range(2)]
        for ky, path in zip(bins, paths):
            command(ky, "build", BENCH / f"http_compare/{name}.ky", "-o", path)
        for label, runs in compare(*paths)["batchNs"].items():
            for run in runs:
                record("HTTP", name, int(label == "after"), median(run) / 10000)
    paths = [tmp / f"orientation-{v}" for v in range(2)]
    for ky, path in zip(bins, paths):
        command(ky, "build", BENCH / "geometry/orientation.ky", "-o", path)
    for run, v in pairs(6):
        startup, samples = sample(paths[v])
        if run >= 0:
            record("geometry", "startup", v, startup)
            record("geometry", "orientation", v, median(samples))
    for v, ky in enumerate(bins):
        output = tmp / f"gui-{v}.json"
        command(sys.executable, BENCH / "run_native_benchmark.py", "--ky", ky, "--build",
                tmp / f"apps-{v}", "--output", output)
        for name, item in json.loads(output.read_text())["workloads"].items():
            for field in ("wall_seconds", "first_layout_seconds", "layout_pass_seconds"):
                for seconds in item["kyna"].get(field, []):
                    record("desktop", name + " " + field.removesuffix("_seconds"), v, seconds * 1e9)


def proxy(bins, tmp, record):
    import threading
    sys.path.insert(0, str(BENCH / "http_compare"))
    from http_compare.compare import Handler, Upstream, trial
    with Upstream(("127.0.0.1", 0), Handler) as server:
        binaries = []
        source = f'''const app = http.server();
fn health(req:any):any {{ return "ready"; }}
fn plain(req:any):any {{ return fetch("http://127.0.0.1:{server.server_port}/plain").text(); }}
app.get("/health",health);
app.get("/plain",plain);
app.listen();'''
        for v, ky in enumerate(bins):
            binary = tmp / f"proxy-{v}"
            subprocess.run([ky, "build", "-", "-o", binary], text=True, input=source, check=True)
            binaries.append(binary)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for size, count in [(2, 1000), (131072, 256)]:
                server.plain_body = b"x" * size
                for clients in (1, 3):
                    n = count - count % clients
                    key = f"{size} B x {clients}"
                    for run, v in pairs(6):
                        result = trial(binaries[v], server, n, clients, "/plain")
                        if run >= 0:
                            record("proxy", key + " p95", v, result["p95_ms"] * 1e6)
                            record("proxy", key + " per request", v, 1e9 / result["rps"])
                            record("proxy", key + " CPU", v, result["process_cpu_ms"] * 1e6 / n)
        finally:
            server.shutdown()
