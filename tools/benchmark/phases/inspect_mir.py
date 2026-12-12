"""Inspect two distinct native service programs under one Cargo target."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def inspect(cli, source):
    start = time.perf_counter_ns()
    output = subprocess.check_output([cli, "mir", source], timeout=600)
    elapsed = time.perf_counter_ns() - start
    if source.stem.encode() not in output:
        raise RuntimeError(f"stale MIR for {source.name}")
    return elapsed, hashlib.sha256(output).hexdigest()


def compare(cli, baseline, root):
    files = [root / f"marker_{suffix}.ky" for suffix in ("one", "two")]
    for f in files:
        f.write_text('print(json.parse("{\\"' + f.stem + '\\":1}").' + f.stem + ');\n')
    report, expected = {}, {}
    # Run in blocks. An older compiler can invalidate the newer crate's
    # artifacts when both versions use the same Cargo target directory.
    for label, binary in (("before", baseline), ("after", cli)):
        if not binary:
            continue
        samples = []
        for source in files * 3:
            ns, digest = inspect(binary, source)
            if expected.setdefault(source.name, digest) != digest:
                raise RuntimeError(f"inconsistent MIR for {source.name}")
            samples.append(ns)
        report[label] = dict(firstNs=samples[0], repeatNs=samples[1:],
                             medianRepeatNs=statistics.median(samples[1:]),
                             cliSha256=hashlib.sha256(binary.read_bytes()).hexdigest())
    if len(set(expected.values())) != 2:
        raise RuntimeError("distinct programs emitted identical MIR")
    with ThreadPoolExecutor(max_workers=2) as pool:
        for source, (_, digest) in zip(files, pool.map(lambda f: inspect(cli, f), files)):
            if digest != expected[source.name]:
                raise RuntimeError("concurrent inspection mixed source files")
    return dict(results=report, mirSha256=expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("--baseline", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        print(json.dumps(compare(args.cli.resolve(), args.baseline and args.baseline.resolve(),
                                 Path(directory)), indent=2))
