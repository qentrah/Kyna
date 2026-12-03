"""Compare persisted to-do operations in Kyna, Rust, C++, Python, and JavaScript."""
import argparse
import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=Path("target/release/ky"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cxx", default=os.environ.get("CXX", "c++"))
    parser.add_argument("--boost-include", type=Path, help="directory containing boost/json.hpp")
    args = parser.parse_args()
    ky = args.ky.resolve()
    rounds = 10
    counts = [12, 120]
    report = {
        "platform": platform.platform(),
        "versions": {
            "Kyna": subprocess.check_output([ky, "--version"], text=True).strip(),
            "Rust": subprocess.check_output(["rustc", "--version"], text=True).strip(),
            "C++": subprocess.check_output([args.cxx, "--version"], text=True).splitlines()[0],
            "Python": platform.python_version(),
            "JavaScript": subprocess.check_output(["node", "--version"], text=True).strip(),
        },
        "metric": "Process launch through save, reload, output, and exit (ms)",
        "warmups_per_case": 1,
        "rounds_per_case": rounds,
        "cases": [],
    }
    with tempfile.TemporaryDirectory() as scratch:
        binary = Path(scratch) / "tasks"
        subprocess.run([ky, "build", HERE / "tasks.ky", "-o", binary], check=True)
        subprocess.run([
            "cargo", "build", "--release", "--locked", "--manifest-path", HERE / "Cargo.toml",
            "--target-dir", scratch,
        ], check=True)
        cpp = Path(scratch) / "tasks-cpp"
        includes = ["-I", args.boost_include] if args.boost_include else []
        subprocess.run([args.cxx, "-std=c++17", "-O3", "-DNDEBUG", *includes,
                        HERE / "tasks.cpp", "-o", cpp], check=True)
        programs = [
            ("Kyna", [binary]),
            ("Rust", [Path(scratch) / "release" / "todo-benchmark"]),
            ("C++", [cpp]),
            ("Python", [sys.executable, HERE / "tasks.py"]),
            ("JavaScript", ["node", HERE / "tasks.mjs"]),
        ]
        for count in counts:
            expected = [
                {"title": f"Task {i}", "done": i % 2 == 0 and i % 6 != 0}
                for i in range(count)
            ]
            samples = {name: [] for name, _ in programs}
            for run in range(rounds + 1):
                offset = run % len(programs)
                for name, cmd in programs[offset:] + programs[:offset]:
                    with tempfile.TemporaryDirectory(dir=scratch) as work:
                        start = time.perf_counter_ns()
                        output = subprocess.check_output([*cmd, str(count)], cwd=work)
                        elapsed = (time.perf_counter_ns() - start) / 1e6
                        stored = (Path(work) / "tasks.json").read_bytes()
                        if any(json.loads(data) != expected for data in (output, stored)):
                            raise ValueError(f"{name} produced incorrect tasks at size {count}")
                        if run:
                            samples[name].append(elapsed)
            report["cases"].append({
                "tasks": count,
                "saves": count + len(range(0, count, 2)) + len(range(0, count, 6)),
                "samples_ms": samples,
                "median_ms": {name: statistics.median(s) for name, s in samples.items()},
            })
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
