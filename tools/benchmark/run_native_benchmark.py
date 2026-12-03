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


def sample(command, expected, repetitions, environment, require_layout=False):
    timings = []
    memory = []
    layouts = []
    layout_passes = []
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
        if require_layout:
            matches = re.findall(r"^KYNA_GUI_FIRST_LAYOUT_NS=(\d+) PASS_NS=(\d+)$", result.stderr, re.MULTILINE)
            if len(matches) != 1:
                raise RuntimeError(f"Expected one completed window layout: {result.stderr}")
            first, layout_pass = map(int, matches[0])
            if not 0 < layout_pass <= first:
                raise RuntimeError(f"Invalid window timings: {result.stderr}")
            if index >= 2:
                layouts.append(first / 1e9)
                layout_passes.append(layout_pass / 1e9)
        if index >= 2:
            timings.append(elapsed)
            memory.append(peak)
    measurement = {"wall_seconds": timings, "median_seconds": statistics.median(timings),
                   "peak_rss_bytes": memory}
    if require_layout:
        measurement.update(first_layout_seconds=layouts,
                           median_first_layout_seconds=statistics.median(layouts),
                           layout_pass_seconds=layout_passes,
                           median_layout_pass_seconds=statistics.median(layout_passes))
    return measurement


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", type=pathlib.Path, required=True)
    parser.add_argument("--ky", type=pathlib.Path, required=True)
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--ui-only", action="store_true", help="run the GUI workloads only")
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
    cases = [("gui", "gui", "1000", 1000, [])]
    if not args.ui_only:
        cases.insert(0, ("geometry", "geometry", "4000", 1000, []))
    cases.extend(("window_" + str(rows), "window_layout", str(rows * 3), rows, [str(rows)])
                 for rows in (16, 256))
    compile_times = {}
    for name, source_name, expected, iterations, arguments in cases:
        source = root / "tools/benchmark/programs/native" / (source_name + ".ky")
        binary = build / (source_name + (".exe" if os.name == "nt" else ""))
        if source_name not in compile_times:
            started = time.perf_counter()
            subprocess.run([ky, "build", source, "-o", binary], check=True)
            compile_times[source_name] = time.perf_counter() - started
        layout = source_name == "window_layout"
        environment.pop("KYNA_GUI_MEASURE_LAYOUT", None)
        if layout:
            environment["KYNA_GUI_MEASURE_LAYOUT"] = "1"
        report["workloads"][name] = {
            "correct": True, "expected_output": expected, "iterations": iterations, "arguments": arguments,
            "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
            "kyna": sample([str(binary), *arguments], expected, args.repetitions, environment, layout),
            "compile_seconds": compile_times[source_name], "native_artifact_bytes": binary.stat().st_size,
            "cli_bytes": ky.stat().st_size}
    report["measurement_scope"] = "Compiled executable startup and execution"
    if args.baseline:
        baseline = json.loads(args.baseline.read_text())
        if baseline.get("schema") != report["schema"] or baseline.get("platform") != report["platform"]:
            raise RuntimeError("Baseline schema and platform must match")
        for name, workload in report["workloads"].items():
            before = baseline["workloads"].get(name)
            if before is None:
                continue
            if (before["source_sha256"] != workload["source_sha256"]
                    or before.get("arguments", []) != workload["arguments"] or not before["correct"]):
                raise RuntimeError(f"Baseline workload changed: {name}")
            workload["baseline_change_percent"] = {
                engine: (workload[engine]["median_seconds"] / before[engine]["median_seconds"] - 1) * 100
                for engine in ["kyna"]}
            if "median_first_layout_seconds" in before["kyna"]:
                metric = "median_first_layout_seconds"
                workload["first_layout_change_percent"] = (
                    workload["kyna"][metric] / before["kyna"][metric] - 1) * 100
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(args.output)


if __name__ == "__main__":
    main()
