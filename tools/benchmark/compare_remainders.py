#!/usr/bin/env python3
"""Time source-level integer remainder evaluations in the million-input prime workload."""
import argparse
import json
import math
import os
import platform
import statistics
import subprocess
import tempfile
from pathlib import Path

from compare_cpp import PROGRAMS, ROOT, measure, sha256_file

LIMIT = 1_000_000


def count_operations(limit):
    """Count trial divisors via an independent sieve, outside the timed programs."""
    smallest_factor = [0] * (limit + 1)
    for factor in range(2, math.isqrt(limit) + 1):
        if smallest_factor[factor] == 0:
            for n in range(factor * factor, limit + 1, factor):
                if smallest_factor[n] == 0:
                    smallest_factor[n] = factor
    operations = primes = 0
    for n in range(2, limit + 1):
        # Composites stop at the first divisor. Primes test through floor(sqrt(n)).
        last_divisor = smallest_factor[n] or math.isqrt(n)
        operations += last_divisor - 1
        primes += smallest_factor[n] == 0
    return operations, primes


def archived_cpp(path, prime_count, operations, cpp_source):
    data = json.loads(path.read_text(encoding="utf-8"))
    if "workloads" in data:  # Original compare_cpp.py timing report
        row = data["workloads"]["prime_limit"]
        if row["arguments"] != [str(LIMIT)] or row["expected"] != prime_count:
            raise ValueError("C++ report has a different input or expected output")
        return row["samples_ms"]["cpp"], {
            "source_report": path.name, "source_report_sha256": sha256_file(path),
            "platform": data["platform"], "compiler": data["cpp_version"],
            "flags": data["cpp_flags"], "warmups": data["warmups"],
        }
    matches_workload = (data["limit"] == LIMIT and data["expected_prime_count"] == prime_count
                        and data["operation_count"] == operations
                        and data["source_sha256"]["cpp"] == sha256_file(cpp_source))
    if not matches_workload:
        raise ValueError("C++ report describes a different input, operation count or program")
    row = data["results"]["cpp"]
    return row["samples_ms"], row["provenance"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--rustc", default=os.getenv("RUSTC", "rustc"))
    parser.add_argument("--lua", default="lua", help="Lua 5.3/5.4 with 64-bit integers")
    reference = parser.add_mutually_exclusive_group()
    reference.add_argument("--cpp-executable", type=Path, help="already built native/prime_limit.cpp")
    reference.add_argument("--cpp-report", type=Path, help="reuse archived prime_limit samples")
    parser.add_argument("--rounds", type=int, default=8)
    parser.add_argument("--warmups", type=int, default=2)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.rounds < 2 or args.warmups < 0:
        parser.error("use at least two samples and a nonnegative warmup count")

    operations, prime_count = count_operations(LIMIT)
    sources = {key: PROGRAMS / "native" / f"prime_limit.{ext}"
               for key, ext in [("kyna", "ky"), ("rust", "rs"), ("lua", "lua"), ("cpp", "cpp")]}
    rust_flags = ["-C", "opt-level=2"]
    env = os.environ.copy()
    env.pop("KYNA_PRECOMPILE_RUNTIME", None)
    env["RUSTC"] = args.rustc
    with tempfile.TemporaryDirectory(prefix="kyna-remainder-") as directory:
        suffix = ".exe" if os.name == "nt" else ""
        programs = {key: Path(directory) / (key + suffix) for key in ["kyna", "rust"]}
        subprocess.run([args.ky.resolve(), "build", sources["kyna"], "-o", programs["kyna"]], env=env, check=True)
        subprocess.run([args.rustc, *rust_flags, sources["rust"], "-o", programs["rust"]], env=env, check=True)
        programs["lua"] = (args.lua, sources["lua"])
        if args.cpp_executable:
            programs["cpp"] = args.cpp_executable.resolve()
        executable_hashes = {key: sha256_file(binary) for key, binary in programs.items() if key != "lua"}
        timed = measure(programs, [str(LIMIT)], prime_count, args.rounds, env, warmups=args.warmups)

    samples = timed["samples_ms"]
    results = {key: {"measurement": "current"} for key in samples}
    if args.cpp_executable:
        results["cpp"]["provenance"] = {"platform": platform.platform(), "warmups": args.warmups,
                                         "executable_sha256": executable_hashes["cpp"]}
    elif args.cpp_report:
        samples["cpp"], provenance = archived_cpp(args.cpp_report, prime_count, operations, sources["cpp"])
        results["cpp"] = {"measurement": "historical", "provenance": provenance}
    for key, values in samples.items():
        if not values or not all(math.isfinite(v) and v > 0 for v in values):
            raise ValueError(f"invalid {key} timing samples")
        median_ms = statistics.median(values)
        results[key].update(samples_ms=values, median_ms=median_ms,
                            million_ops_per_second=operations / (median_ms * 1000))
    report = {
        "workload": "integer trial division",
        "operation": "one source-level n % d evaluation", "operation_count": operations,
        "limit": LIMIT, "expected_prime_count": prime_count, "platform": platform.platform(),
        "warmups": args.warmups, "rounds": args.rounds,
        "timing": "process wall time including startup, loop control, comparisons and output",
        "rust_flags": rust_flags, "kyna_version": subprocess.check_output([args.ky, "--version"], text=True).strip(),
        "rustc_version": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
        "lua_version": subprocess.check_output([args.lua, "-v"], stderr=subprocess.STDOUT, text=True).strip(),
        "kyna_compiler_sha256": sha256_file(args.ky),
        "source_sha256": {key: sha256_file(source) for key, source in sources.items()},
        "executable_sha256": executable_hashes, "results": results,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
