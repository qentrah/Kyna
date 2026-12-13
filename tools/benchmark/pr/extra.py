"""Additional arithmetic checks and optional, separately maintained Kyna Labs fixtures."""
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import shutil
import subprocess

from workloads import BENCH, command, pairs


def arithmetic(bins, tmp, record):
    from arithmetic.measure import OPERATIONS, reference
    template = (BENCH / "arithmetic/kernel.ky.in").read_text()
    for name, (symbol, operation) in OPERATIONS.items():
        print("Arithmetic", name, flush=True)
        source = tmp / (name + ".ky")
        source.write_text(template.replace("@OP@", symbol))
        binaries = [tmp / f"{name}-{v}" for v in range(2)]
        for ky, binary in zip(bins, binaries):
            command(ky, "build", source, "-o", binary)
        from compare_cpp import measure
        iterations, seed = 8_000_000, 67
        result = measure(dict(enumerate(binaries)), [str(iterations), str(seed)],
                         reference(iterations, seed, operation), 6, None, warmups=1)
        for v, samples in result["samples_ms"].items():
            for value in samples:
                record("arithmetic", name, v, value * 1e6)


def labs(directory, bins, tmp, record):
    root = Path(directory).resolve()
    files = ["algorithms/run.py", "algorithms/bench.ky", "neural/network.ky",
             "neural/work/digits.json"]
    hashes = {name: hashlib.sha256((root / name).read_bytes()).hexdigest() for name in files}
    spec = importlib.util.spec_from_file_location("algorithm_oracles", root / files[0])
    algorithms = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(algorithms)
    for v, ky in enumerate(bins):
        path = tmp / f"sort-{v}"
        command(ky, "build", root / files[1], "-o", path)
        algorithms.ENGINES[v] = [path]
    for index, (name, size, repeats) in enumerate(algorithms.CASES, 1):
        args = [index, size, 910, repeats]
        expected = algorithms.reference(*args)
        for run, v in pairs(12):
            elapsed = algorithms.run(v, args, expected)
            if run >= 0:
                record("algorithms", name, v, elapsed)

    (tmp / "work").mkdir()
    shutil.copyfile(root / files[3], tmp / "work/digits.json")
    binaries = [tmp / f"digits-{v}" for v in range(2)]
    for ky, path in zip(bins, binaries):
        command(ky, "build", root / files[2], "-o", path)
    reference = None
    for run, v in pairs(6):
        lines = subprocess.check_output([binaries[v], "30", "12", "96"], cwd=tmp,
                                        text=True, timeout=90).splitlines()
        timings, counts, losses = lines[:-1:3], lines[1:-1:3], lines[2:-1:3]
        weights = json.loads(lines[-1])
        if list(map(int, counts)) != [36539, 363, 143, 13740, 361, 305, 29280]:
            raise ValueError("digit prediction mismatch")
        if len(weights) != 2410 or len(timings) != 7 or len(losses) != 7:
            raise ValueError("incomplete training output")
        values = list(map(float, losses)) + weights
        if not all(map(math.isfinite, values)):
            raise ValueError("nonfinite model")
        if reference is None:
            reference = values
        if any(abs(a - b) > 1e-10 for a, b in zip(reference, values)):
            raise ValueError("model or loss changed")
        if run >= 0:
            for i, name in [(0, "training"), (3, "fine tuning"), (6, "inference")]:
                record("digits", name, v, int(timings[i]))
    return hashes
