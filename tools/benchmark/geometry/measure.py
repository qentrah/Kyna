"""Measure native orientation kernels separately from process and SDK startup."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def reference(work):
    (work / "src").mkdir()
    (work / "src/main.rs").write_bytes((HERE / "reference.rs").read_bytes())
    (work / "Cargo.lock").write_bytes((ROOT / "Cargo.lock").read_bytes())
    manifest = work / "Cargo.toml"
    manifest.write_text(
        '[package]\nname="ky-geometry-ref"\nversion="0.0.0"\nedition="2021"\n[dependencies]\n'
        f'kyna-sdk={{path={json.dumps(str(ROOT/"crates/kyna-sdk"))}, features=["interactive"]}}\n'
        f'kyna-science={{path={json.dumps(str(ROOT/"crates/kyna-science"))}}}\n')
    subprocess.run(["cargo", "build", "--release", "--offline", "--manifest-path", manifest,
                    "--target-dir", ROOT / "target"], check=True)
    return ROOT / "target/release/ky-geometry-ref"


def launch(binary, arg, expected):
    start = time.perf_counter_ns()
    result = subprocess.check_output([binary, str(arg)], timeout=30)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    actual, nanos = map(int, result.split())
    if actual != expected or nanos < 1:
        raise ValueError(result)
    return elapsed, nanos / 1e6


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    args = parser.parse_args()
    count = 500000
    expected = count // 5 * 2
    report = {"schema": "geometry/v1", "calls": count, "expected": expected, "warmups": 1,
              "rounds": 12, "results": {}}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        binaries = {"rust": reference(work)}
        for key, cli in [("kyna", args.ky), ("baseline", args.baseline)]:
            if cli:
                binaries[key] = work / key
                subprocess.run([cli.resolve(), "build", HERE / "orient.ky", "-o", binaries[key]], check=True)
        for name, binary in binaries.items():
            first, _ = launch(binary, count, expected)
            report["results"][name] = {"first_launch_ms": first, "repeat_ms": [], "kernel_ms": [],
                                       "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest()}
        for i in range(12):
            names = list(binaries)
            offset = i % len(names)
            for key in names[offset:] + names[:offset]:
                wall, kernel = launch(binaries[key], count, expected)
                row = report["results"][key]
                row["repeat_ms"].append(wall)
                row["kernel_ms"].append(kernel)
        for key, row in report["results"].items():
            row["median_repeat_ms"] = statistics.median(row["repeat_ms"])
            row["median_kernel_ms"] = statistics.median(row["kernel_ms"])
            print(key, row["median_kernel_ms"])
        launch(binaries["rust"], "session", 100)
        report["sdk_ms_per_100_fresh_sessions"] = [
            launch(binaries["rust"], "session", 100)[1] for _ in range(12)]
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
