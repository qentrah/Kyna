"""Attribute fresh standalone builds using the release CLI and isolated runtime caches."""
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "tools/benchmark/programs/primes.kyna"


def sample(ky, folder, mode, state):
    env = dict(os.environ, CARGO_TARGET_DIR=str(folder))
    if mode == "auto":
        env.pop("KYNA_PRECOMPILE_RUNTIME", None)
    else:
        env["KYNA_PRECOMPILE_RUNTIME"] = str(int(mode == "required"))
    exe = folder / (state + (".exe" if os.name == "nt" else ""))
    metrics = folder / (state + ".json")
    start = time.perf_counter_ns()
    subprocess.run([ky, "build", SOURCE, "-o", exe, "--metrics-file", metrics],
                   cwd=ROOT, check=True, env=env, timeout=180)
    elapsed = time.perf_counter_ns() - start
    if subprocess.check_output([exe], timeout=30).strip() != b"5133":
        raise ValueError("wrong prime count")
    if any(folder.glob("kyna-standalone-runtime/*/*.rlib")) != (mode != "inline"):
        raise ValueError("unexpected runtime cache state")
    data = json.loads(metrics.read_text())
    stages = {r["phase"]: r["nanoseconds"] for r in data["native_stages"] + data["phases"]}
    return dict(mode=mode, cache=state, wall_ns=elapsed, **stages)


def run():
    artifacts = subprocess.check_output(["cargo", "build", "--release", "--locked", "-p", "ky",
                                        "--bin", "ky", "--message-format=json"], text=True, cwd=ROOT)
    ky = Path(next(a["executable"] for a in map(json.loads, artifacts.splitlines())
                   if a.get("executable") and a["target"]["name"] == "ky"))
    rows = []
    modes = ["auto", "required", "inline"]
    for i, order in enumerate(itertools.permutations(modes)):
        for mode in order:
            with tempfile.TemporaryDirectory() as tmp:
                for state in ["cold", "warm"]:
                    rows.append(dict(round=i+1, **sample(ky, Path(tmp), mode, state)))
    for mode in modes:
        for state in ["cold", "warm"]:
            group = [r for r in rows if r["mode"] == mode and r["cache"] == state]
            print(mode, state, {k: round(statistics.median(r[k] for r in group)/1e6, 4)
                                for k in ("wall_ns","check","emission","runtime","rustc_including_link")})
    return dict(platform=platform.platform(), rustc=subprocess.check_output(["rustc","-Vv"],text=True),
                revision=subprocess.check_output(["git","rev-parse","HEAD"],cwd=ROOT,text=True).strip(),
                dirty=bool(subprocess.check_output(["git","status","--porcelain"],cwd=ROOT)),
                release_cli_sha256=hashlib.sha256(ky.read_bytes()).hexdigest(), samples=rows)


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(json.dumps(run(), indent=2)+"\n")
