#!/usr/bin/env python3
"""Measure compiled geometry and GUI workloads."""
import argparse
import hashlib
import json
import os
import pathlib
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time


def sample(command, expected, repetitions, environment):
    timings = []
    memory = []
    for index in range(repetitions + 2):
        started = time.perf_counter_ns()
        with tempfile.TemporaryDirectory(prefix="kyna-native-rss-") as directory:
            rss_file = pathlib.Path(directory) / "rss.txt"
            supported = pathlib.Path("/usr/bin/time").is_file() and sys.platform in {"darwin", "linux"}
            measured = (["/usr/bin/time", "-l" if sys.platform == "darwin" else "-v",
                         "-o", str(rss_file), *command] if supported else command)
            result = subprocess.run(measured, capture_output=True, text=True,
                                    env=environment, timeout=30)
            peak = None
            if supported:
                pattern = (r"(\d+)\s+maximum resident set size" if sys.platform == "darwin"
                           else r"Maximum resident set size \(kbytes\):\s*(\d+)")
                match = re.search(pattern, rss_file.read_text())
                if match:
                    peak = int(match.group(1)) * (1 if sys.platform == "darwin" else 1024)
        elapsed = (time.perf_counter_ns() - started) / 1e9
        if result.returncode or result.stdout.strip() != expected:
            raise RuntimeError(f"Incorrect workload: {command}: {result.stdout} {result.stderr}")
        if index >= 2:
            timings.append(elapsed)
            memory.append(peak)
    return {"wall_seconds": timings, "median_seconds": statistics.median(timings),
            "peak_rss_bytes": memory}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", type=pathlib.Path, required=True)
    parser.add_argument("--ky", type=pathlib.Path, required=True)
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--baseline", type=pathlib.Path)
    args = parser.parse_args()
    if args.repetitions < 3:
        parser.error("use at least three measured repetitions")
    root = pathlib.Path(__file__).resolve().parents[2]
    build, ky = args.build.resolve(), args.ky.resolve()
    build.mkdir(parents=True, exist_ok=True)
    environment = os.environ.copy()
    report = {"schema": "kyna.native-workloads/v2", "informational": True,
              "platform": platform.platform(), "warmups": 2,
              "repetitions": args.repetitions, "workloads": {}}
    for name, expected in [("geometry", "4000"), ("gui", "1000")]:
        source = root / "tools/benchmark/programs/native" / (name + ".ky")
        binary = build / (name + (".exe" if os.name == "nt" else ""))
        started = time.perf_counter()
        subprocess.run([ky, "build", source, "-o", binary], check=True)
        compile_seconds = time.perf_counter() - started
        report["workloads"][name] = {
            "correct": True, "expected_output": expected, "iterations": 1000,
            "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
            "kyna": sample([str(binary)], expected, args.repetitions, environment),
            "compile_seconds": compile_seconds, "native_artifact_bytes": binary.stat().st_size,
            "cli_bytes": ky.stat().st_size}
    report["measurement_scope"] = "Compiled executable startup and execution"
    if args.baseline:
        baseline = json.loads(args.baseline.read_text())
        if baseline.get("schema") != report["schema"] or baseline.get("platform") != report["platform"]:
            raise RuntimeError("Baseline schema and platform must match")
        for name, workload in report["workloads"].items():
            before = baseline["workloads"][name]
            if before["source_sha256"] != workload["source_sha256"] or not before["correct"]:
                raise RuntimeError(f"Baseline workload changed: {name}")
            workload["baseline_change_percent"] = {
                engine: (workload[engine]["median_seconds"] / before[engine]["median_seconds"] - 1) * 100
                for engine in ["kyna"]}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(args.output)


if __name__ == "__main__":
    main()
