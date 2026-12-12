"""Run prebuilt orientation fixtures. Reject incomplete and incorrect samples."""
import json
from pathlib import Path
from statistics import median
import subprocess
import sys
from time import perf_counter_ns


def sample(executable):
    start = perf_counter_ns()
    with subprocess.Popen([executable], stdout=subprocess.PIPE, text=True) as proc:
        ready = proc.stdout.readline().strip()
        startup = perf_counter_ns() - start
        output, _ = proc.communicate(timeout=30)
    lines = output.splitlines()
    if proc.returncode or ready != "true" or len(lines) != 9:
        raise RuntimeError(f"{executable}: startup or midpoint check failed")
    timings = []
    for line in lines:
        result, elapsed = map(int, line.split())
        if result != 125000 or elapsed <= 0:
            raise ValueError(f"unexpected result {line}")
        timings.append(elapsed / 500000)
    return startup, timings[2:]


def main(paths):
    runs = {str(Path(path).resolve()): [] for path in paths}
    if len(runs) < 2:
        raise SystemExit("compare.py KYNA_BINARY RUST_BINARY [BASELINE_BINARY]")
    for i in range(6):
        for path in (runs if i % 2 == 0 else reversed(runs)):
            runs[path].append(sample(path))
    for path, samples in runs.items():
        print(json.dumps(dict(name=Path(path).name,
                              startup_ns=median(s for s, _ in samples),
                              ns_per_call=median(median(t) for _, t in samples),
                              samples=samples)))


if __name__ == "__main__":
    main(sys.argv[1:])
