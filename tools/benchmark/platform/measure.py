"""Run from the checkout with a release CLI and local PostgreSQL tools."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

from services import backend, postgres, request, verify_body_limit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def run(*args, stdin=None, status=0, env=None):
    p = subprocess.run(args, input=stdin, capture_output=True, env=env, timeout=300)
    if p.returncode != status:
        raise RuntimeError(f"{Path(args[0]).name} exited {p.returncode}: {p.stderr[:800]!r}")
    return p.stdout if not status else p.stderr


def expect(actual, expected):
    if actual != expected:
        raise ValueError(f"received {str(actual)[:160]}, expected {str(expected)[:160]}")


def sample(action, rounds, units=1, unit="invocations"):
    times = []
    for i in range(rounds + 1):
        start = time.perf_counter_ns()
        action()
        elapsed = (time.perf_counter_ns() - start) / 1e6
        if i:
            times.append(elapsed)
    median = statistics.median(times)
    return dict(samples_ms=times, median_ms=median, units_per_sample=units,
                unit=unit, per_second=units * 1000 / median)


def consumer(work):
    package = work / "consumer"
    (package / "src").mkdir(parents=True)
    (package / "src/main.rs").write_bytes((HERE / "consumer.rs").read_bytes())
    dependency = json.dumps(str(ROOT / "crates/kyna-sdk"))
    (package / "Cargo.toml").write_text(
        '[package]\nname="ky-bench-consumer"\nversion="0.0.0"\nedition="2021"\n'
        f'[dependencies]\nkyna-sdk={{path={dependency}}}\n')
    (package / "Cargo.lock").write_bytes((ROOT / "Cargo.lock").read_bytes())
    target = ROOT / "target"
    run("cargo", "build", "--release", "--offline", "--manifest-path", package / "Cargo.toml",
        "--target-dir", target)
    return target / "release/ky-bench-consumer"


def compiler(ky, work, record):
    source = HERE / "stream.ky"
    cache = dict(os.environ, CARGO_TARGET_DIR=str(work / "cache"))
    cache.pop("KYNA_PRECOMPILE_RUNTIME", None)
    binary = work / "stream"
    def build():
        run(ky, "build", source, "-o", binary, env=cache)
    start = time.perf_counter_ns()
    build()
    cold = (time.perf_counter_ns() - start) / 1e6
    expect(run(binary, "3"), b"0\n1\n2\n")
    record("warm_build", build)
    record("cli_check", lambda: run(ky, "check", source))
    messy = b"fn increment(value:int):int{return value+1;}\n"
    formatted = run(ky, "fmt", "-", stdin=messy)
    if b"return value + 1;" not in formatted:
        raise ValueError("formatter did not normalize spacing")
    expect(run(ky, "fmt", "-", stdin=formatted), formatted)
    record("format", lambda: expect(run(ky, "fmt", "-", stdin=messy), formatted))
    invalid = b"fn f(n:int):int{return n;} f(false);"
    def reject():
        error = json.loads(run(ky, "check", "-", "--diagnostic-format", "json",
                               stdin=invalid, status=1))["diagnostics"][0]
        expect(error["code"], "KSEM1202")
        expect(error["range"]["bytes"], {"start": 29, "end": 34})
    record("type_diagnostic", reject)
    def trace():
        result = run(work / "error_tree", env=dict(os.environ, KYNA_DIAGNOSTIC_FORMAT="json"), status=1)
        error = json.loads(result)["diagnostics"][0]
        expect(error["code"], "KRT2201")
        expect(error["range"]["start"], {"line": 1, "column": 35})
        expect([f["function"] for f in error["callFrames"]], ["inner", "outer", "<module>"])
    record("runtime_error_tree", trace)
    def stream():
        with subprocess.Popen([binary, "50000"], stdout=subprocess.PIPE) as p:
            for i in range(50000):
                expect(p.stdout.readline(), f"{i}\n".encode())
            expect(p.stdout.read(), b"")
            expect(p.wait(timeout=5), 0)
    record("stdout_stream", stream, 50000, "lines")
    return cold


def suite(ky, work, rounds):
    rows = {}
    def record(name, action, units=1, unit="invocations"):
        rows[name] = sample(action, rounds, units, unit)
        print(name, round(rows[name]["median_ms"], 3), "ms", flush=True)
    for name in ("error_tree", "postgres", "security"):
        run(ky, "build", HERE / f"{name}.ky", "-o", work / name)
    sdk = consumer(work)
    cold = compiler(ky, work, record)
    record("sdk_valid_and_invalid", lambda: expect(run(sdk, "1000"), b"2000\n"), 2000, "checks")
    record("hmac_valid_and_changed", lambda: expect(run(work / "security", "5000"), b"5000\n"),
           10000, "verifications")
    with postgres() as env:
        record("live_postgres", lambda: expect(run(work / "postgres", "25", env=env), b"300\n"),
               25, "queries")
    with backend(ky, work) as port:
        verify_body_limit(port)
        chunks = [bytes([65 + i]) * 16384 for i in range(16)]
        def batch(count, body=None):
            for _ in range(count):
                request(port, body)
        record("http_health", lambda: batch(100), 100, "requests")
        record("chunked_echo", lambda: batch(8, chunks), 2, "MiB uploaded")
    return {"cold_build_ms": cold, "results": rows,
            "checks": {"http_oversized_body": 413, "format_idempotent": True,
                       "type_error": "KSEM1202", "runtime_error": "KRT2201",
                       "frames": ["inner", "outer", "<module>"]}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("at least two rounds required")
    ky = args.ky.resolve()
    with tempfile.TemporaryDirectory() as directory:
        report = suite(ky, Path(directory), args.rounds)
    report["source_sha256"] = {
        f.name: hashlib.sha256(f.read_bytes()).hexdigest()
        for f in sorted(HERE.iterdir()) if f.suffix in {".ky", ".py", ".rs"}
    }
    report.update(platform=platform.platform(), rounds=args.rounds, warmups=1,
                  ky_sha256=hashlib.sha256(ky.read_bytes()).hexdigest(),
                  postgres=run("postgres", "--version").decode().strip(),
                  rustc=run("rustc", "-V").decode().strip())
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
