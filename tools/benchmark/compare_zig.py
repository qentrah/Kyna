#!/usr/bin/env python3
"""Measure fresh executables with warm toolchains, then time verified runs."""
import argparse
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile
import time

from compare_remainders import count_operations
from compare_cpp import GAME_CASES, PROGRAMS, ROOT, measure, measurement_orders, paired_ratio, sha256_file

CASES = {
    "prime_limit": [(["1000000"], 78_498)],
    "range_append": [(["4000000"], 4_000_000 * 3_999_999 // 2)],
    "game_sim": [([str(n), str(ticks)], checksum) for n, ticks, checksum in GAME_CASES],
}


def benchmark(args, name, directory, flags):
    arguments, expected = CASES[name][-1]
    sources = {ext: PROGRAMS / "native" / f"{name}.{ext}" for ext in ("ky", "zig")}
    compilers = {"kyna": args.ky.resolve(), "zig": args.zig}
    if args.baseline_ky:
        compilers["baseline_kyna"] = args.baseline_ky.resolve()
    env = os.environ.copy()
    env.pop("KYNA_PRECOMPILE_RUNTIME", None)
    env.pop("KYNA_DIAGNOSTIC_FORMAT", None)
    orders = measurement_orders(compilers)
    builds = {label: [] for label in compilers}
    checks = {label: [] for label in compilers if label != "zig"}
    binaries = {}
    for index in range(args.build_rounds + 1):
        for label in orders[index % len(orders)]:
            work = directory / label / str(index)
            work.mkdir(parents=True)
            # Distinct inputs and output paths avoid reusing a finished binary.
            src = sources["zig" if label == "zig" else "ky"]
            source = work / src.name
            source.write_bytes(src.read_bytes())
            exe = work / ("app.exe" if os.name == "nt" else "app")
            if label == "zig":
                command = [args.zig, "build-exe", source, *flags, f"-femit-bin={exe}"]
            else:
                command = [compilers[label], "build", source, "-o", exe]
            cache = str(directory / label / "cache")
            build_env = dict(env, CARGO_TARGET_DIR=cache, ZIG_GLOBAL_CACHE_DIR=cache)
            start = time.perf_counter_ns()
            subprocess.run(command, check=True, env=build_env)
            builds[label].append((time.perf_counter_ns() - start) / 1e6)
            measure({label: exe}, arguments, expected, 1, env, warmups=0)
            binaries[label] = exe
            if index and label in checks:
                start = time.perf_counter_ns()
                subprocess.run([compilers[label], "check", source], env=build_env, check=True,
                               stdout=subprocess.DEVNULL)
                checks[label].append((time.perf_counter_ns() - start) / 1e6)
    extra_sizes = [measure(binaries, inputs, result, args.rounds, env, warmups=2)
                   for inputs, result in CASES[name][:-1]]
    runtime = measure(binaries, arguments, expected, args.rounds, env, warmups=2)
    first = {k: samples.pop(0) for k, samples in builds.items()}
    traced = {}
    if name == "prime_limit":
        traced = measure({k: exe for k, exe in binaries.items() if k != "zig"},
                         ["200000"], 17984, args.rounds,
                         dict(env, KYNA_DIAGNOSTIC_FORMAT="json"), warmups=2)
    if name == "prime_limit":
        operations, primes = count_operations(int(arguments[0]))
        if primes != expected:
            raise ValueError("independent sieve disagrees with expected prime count")
        runtime["remainder_count"] = operations
        runtime["billion_remainders_per_second"] = {
            label: operations / (ms * 1_000_000) for label, ms in runtime["median_ms"].items()
        }
    return {
        "check_samples_ms": checks,
        "check_median_ms": {k: statistics.median(v) for k, v in checks.items()},
        "traced_runtime": traced,
        "source_sha256": {k: sha256_file(path) for k, path in sources.items()},
        "first_build_ms": first,
        "build_samples_ms": builds,
        "build_median_ms": {k: statistics.median(v) for k, v in builds.items()},
        "runtime": runtime,
        "smaller_inputs": extra_sizes,
        "build_kyna_over_zig": paired_ratio(builds["kyna"], builds["zig"]),
        "runtime_kyna_over_zig": paired_ratio(runtime["samples_ms"]["kyna"],
                                             runtime["samples_ms"]["zig"]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--baseline-ky", type=Path)
    parser.add_argument("--zig", default="zig")
    parser.add_argument("--zig-target")
    parser.add_argument("--build-rounds", type=int, default=4)
    parser.add_argument("--rounds", type=int, default=12)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if min(args.build_rounds, args.rounds) < 2:
        parser.error("at least two samples per phase are required")
    flags = ["-O", "ReleaseFast", "-fllvm", "-lc"]
    if args.zig_target:
        flags.extend(["-target", args.zig_target, "-mcpu", "native"])
    report = {
        "platform": platform.platform(),
        "zig": subprocess.check_output([args.zig, "version"], text=True).strip(),
        "zig_flags": flags,
        "rustc": subprocess.check_output([os.getenv("RUSTC", "rustc"), "-V"], text=True).strip(),
        "ky_sha256": sha256_file(args.ky),
        "workloads": {},
    }
    if args.baseline_ky:
        report["baseline_ky_sha256"] = sha256_file(args.baseline_ky)
    for name in CASES:
        with tempfile.TemporaryDirectory(prefix="kyna-zig-") as directory:
            row = benchmark(args, name, Path(directory), flags)
            report["workloads"][name] = row
            print(name, "build ms", row["build_median_ms"], "run ms", row["runtime"]["median_ms"])
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
