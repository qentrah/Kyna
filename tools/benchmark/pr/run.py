"""Compare isolated base and head release builds on a single idle machine."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import platform
import shlex
import subprocess
import tempfile

import workloads
import extra
from workloads import ROOT


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def launcher(binary, directory):
    # Host projects and precompiled runtimes must not leak across revisions.
    directory.mkdir()
    path = directory / "ky"
    path.write_text("#!/bin/sh\nexport CARGO_TARGET_DIR=" + shlex.quote(str(directory)) +
                    "\nexec " + shlex.quote(str(binary)) + ' "$@"\n')
    path.chmod(0o700)
    return path


def write_samples(path, report):
    # Keep one workload per line so timing arrays do not dominate code review.
    metadata = {k: v for k, v in report.items() if k != "samples"}
    lines = [json.dumps(metadata, indent=2).rstrip()[:-2] + ',', '  "samples": {']
    entries = [f"    {json.dumps(key)}: {json.dumps(row, allow_nan=False)}"
               for key, row in report["samples"].items()]
    lines.extend([",\n".join(entries), "  }", "}"])
    path.write_text("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--labs", type=Path, help="trusted local Kyna Labs checkout with prepared digits")
    parser.add_argument("base")
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    binaries = [args.before.resolve(), args.after.resolve()]
    if binaries[0].samefile(binaries[1]):
        parser.error("build each revision separately")
    report = dict(base=git("rev-parse", "--verify", args.base + "^{commit}"),
                  head=git("rev-parse", "HEAD"), platform=platform.platform(),
                  rustc=subprocess.check_output(["rustc", "-V"], text=True).strip(),
                  binaries=list(map(digest, binaries)), samples={})
    args.output.mkdir(parents=True, exist_ok=True)
    output = args.output / "results.json"
    for name in ("results.json", "partial.json", "groups.png", "changes.png", "README.md"):
        (args.output / name).unlink(missing_ok=True)

    def record(group, name, version, value, unit="ns"):
        if not math.isfinite(value) or value <= 0:
            raise ValueError(f"invalid {group}/{name} measurement {value}")
        row = report["samples"].setdefault(group + "/" + name,
                                           dict(unit=unit, before=[], after=[]))
        row[("before", "after")[version]].append(value)

    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        bins = [launcher(ky, tmp / f"cache-{i}") for i, ky in enumerate(binaries)]
        for suite in [workloads.programs, workloads.sessions, workloads.executables,
                      workloads.specialized, workloads.proxy, workloads.hosts, extra.arithmetic]:
            print("Running", suite.__name__, flush=True)
            suite(bins, tmp, record)
            write_samples(args.output / "partial.json", report)
        if args.labs:
            report["labs_sha256"] = extra.labs(args.labs, bins, tmp, record)
            write_samples(args.output / "partial.json", report)
    for source in workloads.local.PROGRAMS.glob("*.kyna"):
        for mode in ("check", "build + run"):
            if mode + "/" + source.stem not in report["samples"]:
                raise RuntimeError(f"missing {mode} results for {source.name}")
    if not report["samples"] or not any(k.startswith("check/") for k in report["samples"]):
        raise RuntimeError("no CLI workloads measured")
    if git("rev-parse", "HEAD") != report["head"] or list(map(digest, binaries)) != report["binaries"]:
        raise RuntimeError("checkout or compiler changed during comparison")
    (args.output / "partial.json").replace(output)


if __name__ == "__main__":
    main()
