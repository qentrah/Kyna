#!/usr/bin/env python3
"""Alternate two Kyna builds and check every timed batch."""
import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def compare(program, description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=16)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("at least two rounds are required")
    doc = (ROOT / "README.md").read_bytes()
    source, expected = program(doc.decode("utf-8"))
    samples = {k: {"before": [], "after": []} for k in expected}
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path / "README.md").write_bytes(doc)
        (path / "workload.ky").write_text(source, encoding="utf-8")
        versions = {"before": args.before.resolve(), "after": args.after.resolve()}
        for version, ky in versions.items():
            subprocess.run([ky, "build", "workload.ky", "-o", version], cwd=path, check=True)
        for i in range(-1, args.rounds):
            for version in (reversed(versions) if i % 2 else versions):
                lines = subprocess.check_output([path / version], cwd=path, text=True).splitlines()
                if [line.split()[0] for line in lines] != list(expected):
                    raise ValueError(f"unexpected output from {version}")
                for line in lines:
                    key, elapsed, checksum = line.split()
                    count, result = expected[key]
                    if int(checksum) != count * result:
                        raise ValueError(f"{version} returned {line}, expected {count * result}")
                    if i >= 0:
                        samples[key][version].append(int(elapsed) / count)
    for name, pair in samples.items():
        old, new = map(statistics.median, pair.values())
        print(f"{name:18} {old:10.2f} -> {new:10.2f} ns  {old/new:.2f}x")
    report = {
        "platform": platform.platform(),
        "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
        "readme_sha256": hashlib.sha256(doc).hexdigest(),
        "program_sha256": hashlib.sha256(source.encode()).hexdigest(),
        "cli_sha256": {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in versions.items()},
        "rounds": args.rounds,
        "warmups": 1,
        "iterations_and_expected_result": expected,
        "samples_ns": samples,
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
