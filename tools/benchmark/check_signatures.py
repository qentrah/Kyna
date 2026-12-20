"""Measure warm ky check - times for equal-sized repeated and distinct signatures."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import time


def aliases(count, distinct):
    lines = []
    for i in range(count):
        args = ["str" if distinct and i & (1 << bit) else "int" for bit in range(11)]
        lines.append(f"type T{i:04} = fn({','.join(args)}): int;\n")
    return "".join(lines).encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=Path("target/release/ky"))
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--rounds", type=int, default=8)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    binaries = {"ky": args.ky}
    if args.baseline:
        binaries["baseline"] = args.baseline
    hashes = {key: hashlib.sha256(path.read_bytes()).hexdigest() for key, path in binaries.items()}
    samples = []
    for count in (1024, 2048):
        for distinct in (False, True):
            source = aliases(count, distinct)
            times = {name: [] for name in binaries}
            order = list(binaries)
            for iteration in range(args.rounds + 1):
                for name in order:
                    start = time.perf_counter_ns()
                    subprocess.run([binaries[name], "check", "-"], input=source,
                                   check=True, stdout=subprocess.DEVNULL)
                    elapsed = (time.perf_counter_ns() - start) / 1e6
                    if iteration:
                        times[name].append(elapsed)
                order.reverse()
            for name, runs in times.items():
                median = statistics.median(runs)
                print(name, count, "distinct" if distinct else "repeated", f"{median:.3f} ms")
                samples.append(dict(binary=name, aliases=count, distinct=distinct,
                                    bytes=len(source), median_ms=median, runs_ms=runs))
    if args.output:
        args.output.write_text(json.dumps(dict(sha256=hashes, samples=samples), indent=2) + "\n")


if __name__ == "__main__":
    main()
