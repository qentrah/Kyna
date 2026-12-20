"""Alternate two release compilers' native programs on identical, checked inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time

from services import postgres

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "http"))
from compare import batch

SOURCES = {
    "tasks": HERE.parent / "todo/tasks.ky",
    "json": HERE / "json.ky",
    "text": HERE / "text.ky",
    "sqlite": HERE / "sqlite.ky",
    "postgres": HERE / "postgres.ky",
    "server": HERE.parent / "http/server.ky",
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def version(*command):
    return subprocess.check_output(command, text=True).strip()


def measure(programs, name, count, env=None):
    if name == "tasks":
        expected = [{"title": f"Task {i}", "done": i % 2 == 0 and i % 6 != 0}
                    for i in range(count)]
    elif name == "text":
        expected = sum(42 + len(f"item-{i}") for i in range(count))
    elif name == "json":
        expected = count
    else:
        expected = count * (count - 1) // 2
    samples = {key: [] for key in programs}
    for run in range(13):
        for key in reversed(programs) if run % 2 else programs:
            with tempfile.TemporaryDirectory() as work:
                start = time.perf_counter_ns()
                output = subprocess.check_output([programs[key][name], str(count)],
                                                 cwd=work, env=env, timeout=30)
                elapsed = (time.perf_counter_ns() - start) / 1e6
                if name == "tasks":
                    stored = (Path(work) / "tasks.json").read_bytes()
                    if json.loads(stored) != expected or json.loads(output) != expected:
                        raise ValueError(f"{key}: incorrect saved or printed tasks")
                elif output.strip() != str(expected).encode():
                    raise ValueError(f"{key}: incorrect {name} checksum")
                if run:
                    samples[key].append(elapsed)
    medians = {key: statistics.median(rows) for key, rows in samples.items()}
    print(name, count, medians, flush=True)
    return dict(workload=name, count=count, samples_ms=samples, median_ms=medians)


def http_samples(programs, client):
    samples = []
    for keep, count in [(True, 10000), (False, 500)]:
        for route in ["health", "echo"]:
            for run in range(8):
                for key in reversed(programs) if run % 2 else programs:
                    time.sleep(.25)
                    row = batch([programs[key]["server"]], client, route, 8, count, keep)
                    if row["requests"] != count or row["connections"] != (0 if keep else count):
                        raise ValueError(f"{key}: incorrect request or connection count")
                    samples.append(dict(version=key, keep=keep, workload=route, **row))
    return samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--ky", type=Path, default=Path("target/release/ky"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    compilers = {"base": args.baseline.resolve(), "new": args.ky.resolve()}
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        programs = {}
        for key, compiler in compilers.items():
            programs[key] = {}
            for name, source in SOURCES.items():
                binary = work / f"{name}-{key}"
                subprocess.run([compiler, "build", source, "-o", binary], check=True)
                programs[key][name] = binary
        client = work / "load"
        subprocess.run(["go", "build", "-o", client, HERE.parent / "http/bench.go"], check=True)
        report = dict(
            platform=platform.platform(), rustc=version("rustc", "--version"),
            postgres=version("postgres", "--version"), go=version("go", "version"),
            commit=version("git", "rev-parse", "HEAD"),
            dirty=bool(version("git", "status", "--porcelain")),
            compiler_sha256={k: digest(p) for k, p in compilers.items()},
            source_sha256={k: digest(p) for k, p in SOURCES.items()},
            binary_sha256={k: {n: digest(p) for n, p in files.items()}
                           for k, files in programs.items()},
            client_sha256=digest(client), warmups=1, rounds=12,
            metric="process launch through exit (ms)", cases=[],
        )
        cases = report["cases"]
        for case in [("tasks", 12), ("tasks", 120), ("json", 50000),
                     ("text", 500000), ("sqlite", 1000)]:
            cases.append(measure(programs, *case))
        with postgres() as env:
            cases.append(measure(programs, "postgres", 25, env))
        report["http"] = dict(clients=8, warmups=80, rounds=8,
                              samples=http_samples(programs, client))
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
