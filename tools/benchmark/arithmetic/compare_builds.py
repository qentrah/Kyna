"""Compare two release CLIs using the same verified arithmetic inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
from measure import HERE, OPERATIONS, reference, run_once


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    builds = {"before": args.before.resolve(), "after": args.after.resolve()}
    count, seed = 20000000, 67
    data = {"iterations": count, "seed": seed, "warmups": 1, "results": {},
            "compiler_sha256": {k: hashlib.sha256(p.read_bytes()).hexdigest() for k, p in builds.items()}}
    with tempfile.TemporaryDirectory() as tmp:
        for name, (symbol, op) in OPERATIONS.items():
            expected = reference(count, seed, op)
            source = Path(tmp) / f"{name}.ky"
            source.write_text((HERE / "kernel.ky.in").read_text().replace("@OP@", symbol))
            for label, binary in builds.items():
                subprocess.run([binary, "build", source, "-o", Path(tmp) / label], check=True)
            samples = {k: [] for k in builds}
            for i in range(13):
                for label in list(builds)[::(-1 if i % 2 else 1)]:
                    ms = run_once([Path(tmp) / label], count, seed, expected)
                    if i:
                        samples[label].append(ms)
            data["results"][name] = {"expected": expected, "samples_ms": samples,
                "median_ms": {k: statistics.median(v) for k, v in samples.items()}}
            print(name, data["results"][name]["median_ms"], flush=True)
    args.output.write_text(json.dumps(data, indent=2) + "\n")


if __name__ == "__main__":
    main()
