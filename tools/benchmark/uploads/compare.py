"""Compare native servers on the same verified chunked upload."""
import argparse
import hashlib
import json
import platform
from pathlib import Path
from statistics import median

from check import measure


def compare(before, after):
    size = 131072
    binaries = {"before": before, "after": after}
    samples = {name: [] for name in binaries}
    for index in range(6):
        for name in (reversed(binaries) if index % 2 else binaries):
            rows = measure(binaries[name], (size,))[size]
            samples[name].append([total for _, total in rows])
    return {
        "bytes": size,
        "sha256": {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in binaries.items()},
        "totalNs": samples,
        "medianNs": {k: median(map(median, v)) for k, v in samples.items()},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for size in [1, 4096]:
        parser.add_argument(f"--read-{size}", type=Path, nargs=2, required=True,
                            metavar=("BEFORE", "AFTER"))
    args = parser.parse_args()
    print(json.dumps({"system": platform.system(), "arch": platform.machine(),
                      "read1": compare(*args.read_1), "read4096": compare(*args.read_4096)},
                     indent=2))
