"""Run local language benchmarks affected by changes since the last successful run."""
import argparse
import hashlib
import html
import json
import os
import platform
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROGRAMS = ROOT / "tools/benchmark/programs"
OUT = ROOT / "target/local-bench"
INPUTS = ["Cargo.toml", "Cargo.lock", "crates", "templates", "tests", ".cargo",
          "tools/benchmark/local", "tools/benchmark/programs"]
REPL = {
    "evaluate": ("print(6 * 7);", "42"),
    "services": ('print(parseIP("127.0.0.1"));', "127.0.0.1"),
    "science": ("print(geometryOrientation([0,0], [1,0], [0,1]));", "1"),
    "gui": ('var w = gui.window("bench", 40, 40);\nvar widget = gui.input(w, "ready");\nprint(gui.read(widget));', "ready"),
}
ALL = {"check", "native", *REPL}


def output(*cmd):
    return subprocess.check_output(cmd, cwd=ROOT, text=True).strip()


def snapshot(*, poll=False):
    names = subprocess.check_output(["git", "ls-files", "-co", "--exclude-standard",
                                     "-z", "--", *INPUTS], cwd=ROOT).split(b"\0")
    files = {}
    for name in filter(None, names):
        path = ROOT / os.fsdecode(name)
        try:
            if poll:
                stat = path.stat()
                value = (stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns)
            else:
                value = hashlib.sha256(path.read_bytes()).hexdigest()
            files[os.fsdecode(name)] = value
        except FileNotFoundError:
            pass
    return files


def affected(paths):
    suites = set()
    for path in paths:
        parts = path.split("/")
        if len(parts) > 1 and parts[0] == "crates" and parts[1] in {
                "kyna-services", "kyna-gui", "kyna-science"}:
            suites.update(("native", parts[1].removeprefix("kyna-")))
        elif path.startswith("crates/kyna-compiler/src/backend"):
            suites.add("native")
        elif path.startswith("crates/kyna-compiler/src/evaluator"):
            suites.update(REPL)
        else:
            suites.update(ALL)
    return suites


def launch_times(exe):
    values = {}
    for name in ("first-launch", "repeat-launch"):
        start = time.perf_counter_ns()
        result = subprocess.check_output([exe], timeout=60, text=True)
        values["native/v2/" + name] = time.perf_counter_ns() - start
        if result.strip() != "5133":
            raise ValueError(f"{name} prime count was {result!r}")
    return values


def kernel_time(cli, source, tmp):
    kernel = tmp / ("kernel.exe" if os.name == "nt" else "kernel")
    if not kernel.exists():
        program = tmp / "kernel.kyna"
        functions, marker, tail = source.read_text().rpartition("print(countPrimes(50000));")
        if not marker or tail.strip():
            raise ValueError("Update the prime kernel for the changed fixture")
        program.write_text(functions + (Path(__file__).with_name("kernel.ky")).read_text())
        subprocess.run([cli, "build", program, "-o", kernel], check=True, timeout=300)
    result = subprocess.check_output([kernel], timeout=60, text=True).split()
    if len(result) != 2 or result[0] != "82128" or int(result[1]) <= 0:
        raise ValueError(f"invalid prime kernel output {result!r}")
    return int(result[1])


def measure(cli, suite, tmp):
    phases = tmp / "metrics.json"
    if suite in REPL:
        source, expected = REPL[suite]
        start = time.perf_counter_ns()
        result = subprocess.run([cli, "repl"], input=source+"\n", text=True,
                                capture_output=True, timeout=60, check=True)
        elapsed = time.perf_counter_ns() - start
        lines = result.stdout.replace(">> ", "").splitlines()
        if lines[1:] != [expected] or result.stderr.strip():
            raise ValueError(f"{suite} returned {result.stdout!r} {result.stderr!r}")
        return {suite + "/session": elapsed}
    source = PROGRAMS / ("type_heavy.kyna" if suite == "check" else "primes.kyna")
    command = [cli, "check" if suite == "check" else "build", source, "--metrics-file", phases]
    if suite == "native":
        exe = Path(tempfile.mkdtemp(dir=tmp)) / ("primes.exe" if os.name == "nt" else "primes")
        command.extend(["-o", exe])
    subprocess.run(command, check=True, timeout=300)
    metrics = json.loads(phases.read_text())
    values = {suite+"/"+p["phase"]: p["nanoseconds"] for p in metrics["phases"]}
    if suite == "native":
        values.update(launch_times(exe))
        values["native/v2/kernel-16"] = kernel_time(cli, source, tmp)
    return values


def comparison(before, ns):
    if not before:
        return "First sample"
    if min(ns) > max(before):
        return "Slower across all samples"
    if max(ns) < min(before):
        return "Faster across all samples"
    return "Sample ranges overlap"


def report(data):
    rows = []
    for name, metric in sorted(data["metrics"].items()):
        current = statistics.median(metric["ns"]) / 1e6
        previous = metric["previous_ms"]
        scale = max(current, previous or 0, 0.001)
        bars = []
        for label, value, color in [("Current", current, "var(--chart-1,#248578)"),
                                    ("Previous", previous, "var(--chart-2,#9a769f)")]:
            if value is not None:
                bars.append(f'<div class="row">{label}<div><i style="width:{100*value/scale:.1f}%;'
                            f'background:{color}"></i></div></div>')
        details = f"Current median {current:.3f} ms"
        if previous is not None:
            details += f", previous median {previous:.3f} ms"
        rows.append(f'<section><strong>{html.escape(name)}</strong> · {metric["comparison"]}'
                    + ''.join(bars) + f'<details><summary>Timings</summary>{details}</details></section>')
    return ('<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" '
            'content="width=device-width,initial-scale=1"><title>Local language benchmarks</title>'
            '<style>body{font:15px var(--font-sans,system-ui);margin:0;color:var(--foreground,inherit)}'
            'section{padding:9px 0;border-top:1px solid var(--border,#aaa)}'
            '.row{display:grid;grid-template-columns:78px 1fr;align-items:center;margin:2px 0}'
            '.row i{display:block;height:8px;border-radius:3px}details{margin-top:4px}</style>'
            '<h2>Language update</h2><p>Median elapsed time. Shorter is faster. Compare bars within a phase.</p>'
            + ''.join(rows) + '<details><summary>Changed language inputs</summary><ul>'
            + ''.join(f'<li>{html.escape(p)}</li>' for p in data["changed"]) + '</ul></details></html>')



def run(force):
    state_path = OUT / "latest.json"
    old = json.loads(state_path.read_text()) if state_path.exists() else {}
    files = snapshot()
    previous = old.get("files", {})
    changes = sorted(p for p in files.keys() | previous.keys() if files.get(p) != previous.get(p))
    context = [platform.node(), platform.platform(), output("rustc", "-Vv"), output("cargo", "-V"),
               {k: v for k, v in os.environ.items() if k.startswith("CARGO_PROFILE_")
                or k in {"RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC", "RUSTC_WRAPPER",
                         "CARGO_BUILD_TARGET", "CARGO_INCREMENTAL", "KYNA_PRECOMPILE_RUNTIME"}},
               "cargo dev CLI / ky build default native", "native/v2"]
    compatible = context == old.get("context") and all(
        not p.startswith(("tools/benchmark/local/", "tools/benchmark/programs/")) for p in changes)
    suites = ALL if force or not compatible else affected(changes)
    if not suites:
        print("No language inputs changed.", flush=True)
        return
    print("Affected benchmarks:", ", ".join(sorted(suites)), flush=True)
    artifacts = output("cargo", "build", "--locked", "-p", "ky", "--bin", "ky",
                       "--message-format=json-render-diagnostics")
    cli = next(obj["executable"] for obj in map(json.loads, artifacts.splitlines())
               if obj.get("executable") and obj["target"]["name"] == "ky")
    samples = {}
    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        for suite in sorted(suites):
            for iteration in range(4):
                for key, ns in measure(cli, suite, Path(tmp)).items():
                    if iteration:
                        samples.setdefault(key, []).append(ns)
    if snapshot() != files:
        raise RuntimeError("Sources changed during measurement. Retry on the new sources.")
    history = dict(old.get("history", {})) if compatible else {}
    metrics = {}
    for key, ns in samples.items():
        prior = history.get(key)
        before = statistics.median(prior) / 1e6 if prior else None
        finding = comparison(prior, ns)
        metrics[key] = {"ns": ns, "previous_ms": before, "comparison": finding}
        current = statistics.median(ns) / 1e6
        delta = "" if not before else f" ({(current/before-1):+.1%} vs previous)"
        print(f"{key}: {current:.2f} ms{delta} — {finding}", flush=True)
        history[key] = ns
    data = dict(revision=output("git", "rev-parse", "HEAD"), context=context, files=files,
                changed=changes, suites=sorted(suites), metrics=metrics, history=history,
                cli_sha256=hashlib.sha256(Path(cli).read_bytes()).hexdigest())
    for path, content in [(OUT/"report.html", report(data)), (state_path, json.dumps(data, indent=2))]:
        staging = path.with_suffix(".tmp")
        staging.write_text(content)
        staging.replace(path)
    print(OUT / "report.html", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--all", action="store_true", help="sample every workload")
    parser.add_argument("--watch", action="store_true", help="rerun after local edits settle")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    if args.watch:
        last = None
        while True:
            current = snapshot(poll=True)
            if current != last:
                # Start a fresh runner so edits to the benchmarks also take effect.
                command = [sys.executable, str(Path(__file__).resolve())]
                if args.all:
                    command.append("--all")
                if subprocess.run(command, cwd=ROOT).returncode != 75:
                    last = current
            time.sleep(2)
    with sqlite3.connect(OUT/"lock.sqlite", timeout=0) as lock:
        try:
            lock.execute("BEGIN IMMEDIATE")
        except sqlite3.OperationalError as exc:
            if "locked" not in str(exc):
                raise
            print("Another local benchmark is running in this worktree.", file=sys.stderr)
            return 75
        run(args.all)
    return 0


if __name__ == "__main__":
    sys.exit(main())
