#!/usr/bin/env python3
"""Compare the elapsed time of prebuilt Kyna and C++ programs."""
import argparse
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
PROGRAMS = ROOT / "tools/benchmark/programs"
REFERENCE = "fc361b3638e2bd75adc4f4cac1853871f2f98156"
# Preserve the original inputs and outputs for all five historical pairs.
EXPECTED = {"nested_loops": 396010000, "primes": 5133, "switch_dispatch": 25000,
            "type_heavy": 36, "typed_callbacks": 99990000, "prime_limit": 78498}


def measure(binaries, args, expected, rounds, env):
    samples = {name: [] for name in binaries}
    orders = list(itertools.permutations(binaries))
    for i in range(6 + rounds):
        for name in orders[i % len(orders)]:
            start = time.perf_counter_ns()
            result = subprocess.run([binaries[name], *args], stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE, env=env, close_fds=False, timeout=30)
            elapsed = time.perf_counter_ns() - start
            if result.returncode or result.stdout.splitlines() != [str(expected).encode()]:
                raise RuntimeError(f"{name} exited {result.returncode}: {result.stdout!r} {result.stderr!r}")
            if i >= 6:
                samples[name].append(elapsed / 1_000_000)
    medians = {name: statistics.median(times) for name, times in samples.items()}
    return {"arguments": args, "expected": expected, "samples_ms": samples, "median_ms": medians,
            "kyna_over_cpp": medians["kyna"] / medians["cpp"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--baseline-ky", type=Path, help="also build and time the same programs with an earlier Kyna compiler")
    parser.add_argument("--cxx", default=os.environ.get("CXX", "c++"))
    parser.add_argument("--cpp-dir", type=Path, help="directory containing the five reference C++ sources")
    parser.add_argument("--rounds", type=int, default=32)
    parser.add_argument("--output", type=Path, required=True)
    options = parser.parse_args()
    if options.rounds < 2:
        parser.error("at least two measured rounds are required")

    env = os.environ.copy()
    env.pop("KYNA_DIAGNOSTIC_FORMAT", None)
    rustc = env.get("RUSTC", "rustc")
    if platform.system() == "Darwin" and "MACOSX_DEPLOYMENT_TARGET" not in env:
        deployment = subprocess.check_output([rustc, "--print", "deployment-target"], text=True).strip()
        key, version = deployment.split("=", 1)
        env[key] = version

    compilers = {"kyna": options.ky.resolve()}
    if options.baseline_ky:
        compilers["baseline_kyna"] = options.baseline_ky.resolve()
    report = {"platform": platform.platform(), "rounds": options.rounds, "warmups": 6,
              "compiler_sha256": {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in compilers.items()},
              "deployment_target": env.get("MACOSX_DEPLOYMENT_TARGET"), "cpp_flags": ["-std=c++17", "-O2"],
              "cpp_version": subprocess.check_output([options.cxx, "--version"], text=True).splitlines()[0],
              "rustc_version": subprocess.check_output([rustc, "--version"], text=True).strip(),
              "reference": str(options.cpp_dir) if options.cpp_dir else REFERENCE, "workloads": {}}
    with tempfile.TemporaryDirectory(prefix="kyna-cpp-") as directory:
        build = Path(directory)
        for name, expected in EXPECTED.items():
            args = []
            kyna = PROGRAMS / f"{name}.kyna"
            if name == "prime_limit":
                args = ["1000000"]
                cpp = PROGRAMS / "native/prime_limit.cpp"
                kyna = PROGRAMS / "native/prime_limit.ky"
            elif options.cpp_dir:
                cpp = options.cpp_dir / f"{name}.cpp"
            else:
                path = f"tools/benchmark/programs/{name}.cpp"
                cpp = build / f"{name}.cpp"
                cpp.write_bytes(subprocess.check_output(["git", "show", f"{REFERENCE}:{path}"], cwd=ROOT))
            suffix = ".exe" if os.name == "nt" else ""
            binaries = {lang: build / (name + "-" + lang + suffix) for lang in (*compilers, "cpp")}
            for label, compiler in compilers.items():
                subprocess.run([compiler, "build", kyna, "-o", binaries[label]], check=True, env=env)
            subprocess.run([options.cxx, *report["cpp_flags"], cpp, "-o", binaries["cpp"]], check=True, env=env)
            run = measure(binaries, args, expected, options.rounds, env)
            report["workloads"][name] = run
            times = run["median_ms"]
            print(f"{name:16} Kyna {times['kyna']:8.3f} ms   C++ {times['cpp']:8.3f} ms", flush=True)
    options.output.parent.mkdir(parents=True, exist_ok=True)
    options.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
