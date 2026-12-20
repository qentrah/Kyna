"""Alternate two compiled response.ky programs. Each reports 13 batch timings."""
import hashlib
import json
import statistics
import subprocess
import sys
from pathlib import Path


def compare(old, new):
    paths = {"before": old, "after": new}
    samples = {key: [] for key in paths}
    for trial in range(6):
        for name in (reversed(paths) if trial % 2 else paths):
            rows = subprocess.check_output([paths[name]], text=True, timeout=30).splitlines()
            if len(rows) != 13 or any(int(row) <= 0 for row in rows):
                raise ValueError(f"invalid response benchmark from {name}")
            samples[name].append([int(row) for row in rows[3:]])
    return {"sha256": {key: hashlib.sha256(path.read_bytes()).hexdigest()
                        for key, path in paths.items()},
            "batchNs": samples,
            "medianNsPerFetch": {key: statistics.median(statistics.median(row) for row in runs)
                                  / 10000 for key, runs in samples.items()}}


if __name__ == "__main__":
    print(json.dumps(compare(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()), indent=2))
