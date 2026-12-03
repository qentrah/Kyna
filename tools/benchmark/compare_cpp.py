#!/usr/bin/env python3
"""Compare the elapsed time of prebuilt Kyna and C++ programs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import random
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
GAME_CASES = [
    (1024, 240, 502827225),
    (8192, 240, 1882829121),
    (32768, 240, 1114779253),
]


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        while block := stream.read(1024 * 1024):
            digest.update(block)
    return digest.hexdigest()


def paired_ratio(timings, reference):
    ratios = [elapsed / baseline for elapsed, baseline in zip(timings, reference, strict=True)]
    rng = random.Random(0)
    estimate = sorted(statistics.median(rng.choices(ratios, k=len(ratios))) for _ in range(2000))
    return {"median_ratio": statistics.median(ratios),
            "bootstrap_95_percent": [estimate[50], estimate[1949]]}


def compare_kyna_versions(samples):
    profiles = {
        "fresh": ("kyna", "baseline_kyna"),
        "precompiled": ("precompiled_kyna", "precompiled_baseline_kyna"),
    }
    return {
        profile: paired_ratio(samples[current], samples[baseline])
        for profile, (current, baseline) in profiles.items()
        if current in samples and baseline in samples
    }


def measurement_orders(labels):
    order = tuple(labels)
    rotations = [order[offset:] + order[:offset] for offset in range(len(order))]
    return rotations + [rotation[::-1] for rotation in rotations]


def measure(binaries, args, expected, rounds, env, timeout=30, warmups=6):
    samples = {name: [] for name in binaries}
    orders = measurement_orders(binaries)
    for i in range(warmups + rounds):
        for name in orders[i % len(orders)]:
            start = time.perf_counter_ns()
            executable = binaries[name]
            command = list(executable) if isinstance(executable, tuple) else [executable]
            result = subprocess.run([*command, *args], stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE, env=env, close_fds=False, timeout=timeout)
            elapsed = time.perf_counter_ns() - start
            if result.returncode or result.stdout.splitlines() != str(expected).encode().splitlines():
                raise RuntimeError(f"{name} exited {result.returncode}: {result.stdout!r} {result.stderr!r}")
            if i >= warmups:
                samples[name].append(elapsed / 1_000_000)
    medians = {name: statistics.median(times) for name, times in samples.items()}
    run = {"arguments": args, "expected": expected, "samples_ms": samples, "median_ms": medians}
    if "cpp" in medians:
        run["kyna_over_cpp"] = medians["kyna"] / medians["cpp"]
        run["paired_runtime_vs_cpp"] = {
            name: paired_ratio(timings, samples["cpp"])
            for name, timings in samples.items() if name != "cpp"
        }
    if "rust" in samples:
        run["paired_runtime_vs_rust"] = {
            label: paired_ratio(samples[label], samples["rust"])
            for label in ("kyna", "precompiled_kyna") if label in samples
        }
    if comparison := compare_kyna_versions(samples):
        run["paired_runtime_vs_baseline_kyna"] = comparison
    return run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--baseline-ky", type=Path, help="also build and time the same programs with an earlier Kyna compiler")
    reference_mode = parser.add_mutually_exclusive_group()
    reference_mode.add_argument("--cpp-executable", type=Path, help="reuse a previously built game simulation")
    reference_mode.add_argument("--kyna-only", action="store_true",
                                help="check and time Kyna against the expected outputs (default)")
    reference_mode.add_argument("--build-cpp", action="store_true",
                                help="explicitly compile the C++ reference sources")
    parser.add_argument("--cxx", default=os.environ.get("CXX", "c++"))
    parser.add_argument("--cpp-dir", type=Path, help="directory containing the five reference C++ sources")
    workloads = parser.add_mutually_exclusive_group()
    parser.add_argument("--compare-rust", action="store_true", help="build and time the Rust game")
    parser.add_argument("--lua", type=Path, help="run the game with this Lua 5.3 or 5.4 interpreter")
    parser.add_argument("--luac", type=Path, help="compile the Lua game to bytecode before running it")
    workloads.add_argument("--game-only", action="store_true", help="run only the game simulation sizes")
    workloads.add_argument("--published-spectral", action="store_true",
                           help="test Kyna at the Benchmarks Game spectral-norm sizes")
    workloads.add_argument("--published-nbody", action="store_true",
                           help="test Kyna against the Benchmarks Game n-body workload")
    workloads.add_argument("--published-fannkuch", action="store_true",
                           help="test Kyna on the Benchmarks Game fannkuch-redux workload")
    parser.add_argument("--fannkuch-full", action="store_true",
                        help="include N = 12 with --published-fannkuch")
    parser.add_argument("--nbody-full", action="store_true",
                        help="include 50 million steps with --published-nbody")
    parser.add_argument("--compare-precompiled", action="store_true",
                        help="also time Kyna builds using a precompiled runtime")
    parser.add_argument("--cold-build-rounds", type=int, default=1,
                        help="empty-cache builds per compiler with --compare-precompiled")
    parser.add_argument("--build-rounds", type=int, default=1)
    parser.add_argument("--warmups", type=int, default=6)
    parser.add_argument("--rounds", type=int, default=32)
    parser.add_argument("--output", type=Path, required=True)
    options = parser.parse_args()
    if (options.compare_rust or options.lua) and not options.game_only:
        parser.error("--compare-rust and --lua require --game-only")
    if options.luac and not options.lua:
        parser.error("--luac requires --lua")
    if options.luac:
        options.luac = options.luac.resolve()
        if not options.luac.is_file():
            parser.error("Lua compiler path does not exist")
    if options.lua:
        options.lua = options.lua.resolve()
        if not options.lua.is_file():
            parser.error("Lua interpreter path does not exist")
    if options.cpp_executable and not options.game_only:
        parser.error("--cpp-executable requires --game-only")
    if options.cpp_executable and not options.cpp_executable.is_file():
        parser.error(f"missing C++ executable: {options.cpp_executable}")
    if options.fannkuch_full and not options.published_fannkuch:
        parser.error("--fannkuch-full requires --published-fannkuch")
    if options.warmups < 0:
        parser.error("--warmups cannot be negative")
    if options.nbody_full and not options.published_nbody:
        parser.error("--nbody-full requires --published-nbody")
    published = options.published_spectral or options.published_nbody or options.published_fannkuch
    if options.build_cpp and published:
        parser.error("published workloads use saved C++ measurements")
    build_cpp = options.build_cpp
    if options.rounds < 2:
        parser.error("at least two measured rounds are required")

    if options.cold_build_rounds < 1:
        parser.error("at least one measured cold build is required")

    if options.build_rounds < 1:
        parser.error("at least one measured build is required")

    env = os.environ.copy()
    env.pop("KYNA_DIAGNOSTIC_FORMAT", None)
    env.pop("KYNA_PRECOMPILE_RUNTIME", None)
    rustc = env.get("RUSTC", "rustc")
    if platform.system() == "Darwin" and "MACOSX_DEPLOYMENT_TARGET" not in env:
        deployment = subprocess.check_output([rustc, "--print", "deployment-target"], text=True).strip()
        key, version = deployment.split("=", 1)
        env[key] = version

    compilers = {"kyna": options.ky.resolve()}
    if options.baseline_ky:
        compilers["baseline_kyna"] = options.baseline_ky.resolve()
    precompiled = {}
    if options.compare_precompiled:
        precompiled = {f"precompiled_{label}": executable for label, executable in compilers.items()}
        compilers.update(precompiled)
    report = {"platform": platform.platform(), "rounds": options.rounds, "warmups": options.warmups, "build_rounds": options.build_rounds,
              "compiler_sha256": {k: sha256_file(v) for k, v in compilers.items()},
              "deployment_target": env.get("MACOSX_DEPLOYMENT_TARGET"), "cpp_flags": ["-std=c++17", "-O2"],
              "cpp_version": (subprocess.check_output([options.cxx, "--version"], text=True).splitlines()[0]
                              if build_cpp else None),
              "rustc_version": subprocess.check_output([rustc, "--version"], text=True).strip(),
              "reference": str(options.cpp_dir) if options.cpp_dir else REFERENCE, "workloads": {}}
    if options.compare_rust:
        report["rust_flags"] = ["-C", "opt-level=2"]
    if options.lua:
        report["lua_version"] = subprocess.check_output([options.lua, "-v"], env=env, text=True).strip()
    if options.cpp_executable:
        cpp_binary = options.cpp_executable.resolve()
        report["reference"] = {"kind": "prebuilt", "path": str(cpp_binary),
                               "sha256": sha256_file(cpp_binary)}
    if not build_cpp:
        report["cpp_flags"] = None
        if not options.cpp_executable:
            report["reference"] = {"kind": "expected_outputs"}
    if published:
        report["published_cpp"] = json.loads(
            (PROGRAMS / "published/cpp_baselines.json").read_text(encoding="utf-8"))


    with tempfile.TemporaryDirectory(prefix="kyna-cpp-") as directory:
        build = Path(directory)
        precompiled_envs = {
            label: dict(env, KYNA_PRECOMPILE_RUNTIME="1", CARGO_TARGET_DIR=str(build / label / "0"))
            for label in precompiled
        }
        cases = [] if options.game_only or published else [
            (name, name, ["1000000"] if name == "prime_limit" else [], expected)
            for name, expected in EXPECTED.items()
        ]
        if options.published_spectral:
            cases.extend([("spectral_100", "spectral_norm", ["100"], "1.274219991"),
                          ("spectral_5500", "spectral_norm", ["5500"], "1.274224153")])
        elif options.published_nbody:
            cases.extend([("nbody_1000", "nbody", ["1000"], "-0.169075164\n-0.169087605"),
                          ("nbody_5000000", "nbody", ["5000000"], "-0.169075164\n-0.169083134")])
            if options.nbody_full:
                cases.append(("nbody_50000000", "nbody", ["50000000"], "-0.169075164\n-0.169059907"))
        elif options.published_fannkuch:
            cases.extend([
                ("fannkuch_7", "fannkuch_redux", ["7"], "228\nPfannkuchen(7) = 16"),
                ("fannkuch_10", "fannkuch_redux", ["10"], "73196\nPfannkuchen(10) = 38"),
            ])
            if options.fannkuch_full:
                cases.append(("fannkuch_12", "fannkuch_redux", ["12"],
                              "3968050\nPfannkuchen(12) = 65"))
        else:
            cases.extend((f"game_{actors}", "game_sim", [str(actors), str(frames)], expected)
                         for actors, frames, expected in GAME_CASES)
        built = {}
        for name, source, args, expected in cases:
            if source in {"spectral_norm", "nbody", "fannkuch_redux"}:
                cpp = None
                kyna = PROGRAMS / f"published/{source}.ky"
            elif source in {"prime_limit", "game_sim"}:
                cpp = PROGRAMS / f"native/{source}.cpp"
                kyna = PROGRAMS / f"native/{source}.ky"
            else:
                kyna = PROGRAMS / f"{source}.kyna"
                if not build_cpp:
                    cpp = None
                elif options.cpp_dir:
                    cpp = options.cpp_dir / f"{source}.cpp"
                else:
                    path = f"tools/benchmark/programs/{source}.cpp"
                    cpp = build / f"{source}.cpp"
                    cpp.write_bytes(subprocess.check_output(["git", "show", f"{REFERENCE}:{path}"], cwd=ROOT))
            if source not in built:
                source_inputs = {"kyna": kyna}
                if build_cpp:
                    source_inputs["cpp"] = cpp
                if options.compare_rust:
                    source_inputs["rust"] = PROGRAMS / "native/game_sim.rs"
                if options.lua:
                    source_inputs["lua"] = PROGRAMS / "native/game_sim.lua"
                source_digests = {label: sha256_file(path) for label, path in source_inputs.items()}
                suffix = ".exe" if os.name == "nt" else ""
                binaries = {lang: build / (source + "-" + lang + suffix) for lang in compilers}
                commands = {
                    label: [compiler, "build", kyna, "-o", binaries[label]]
                    for label, compiler in compilers.items()
                }
                check_samples = {}
                if options.compare_rust:
                    binaries["rust"] = build / ("game_sim-rust" + suffix)
                    commands["rust"] = [rustc, *report["rust_flags"], source_inputs["rust"], "-o", binaries["rust"]]
                    checks = {
                        "kyna": [compilers["kyna"], "check", kyna],
                        "rust": [rustc, "--emit=metadata", source_inputs["rust"], "-o", build / "game.rmeta"],
                    }
                    check_samples = {label: [] for label in checks}
                    orders = measurement_orders(checks)
                    for index in range(options.build_rounds):
                        for label in orders[index % len(orders)]:
                            started = time.perf_counter_ns()
                            subprocess.run(checks[label], env=env, check=True, capture_output=True)
                            check_samples[label].append((time.perf_counter_ns() - started) / 1_000_000)
                if options.luac:
                    binaries["lua"] = build / "game_sim.luac"
                    commands["lua"] = [options.luac, "-o", binaries["lua"], source_inputs["lua"]]
                if build_cpp:
                    binaries["cpp"] = build / (source + "-cpp" + suffix)
                    commands["cpp"] = [options.cxx, *report["cpp_flags"], cpp, "-o", binaries["cpp"]]
                elif options.cpp_executable:
                    binaries["cpp"] = cpp_binary
                if precompiled and "first_precompiled_build_ms" not in report:
                    cold_samples = {label: [] for label in precompiled}
                    orders = measurement_orders(precompiled)
                    for round_index in range(options.cold_build_rounds):
                        for label in orders[round_index % len(orders)]:
                            binaries[label].unlink(missing_ok=True)
                            cold_env = dict(precompiled_envs[label],
                                            CARGO_TARGET_DIR=str(build / label / str(round_index)))
                            started = time.perf_counter_ns()
                            subprocess.run(commands[label], check=True, env=cold_env)
                            cold_samples[label].append((time.perf_counter_ns() - started) / 1_000_000)
                    report["first_precompiled_build_ms"] = cold_samples["precompiled_kyna"][0]
                    report["first_precompiled_build_workload"] = name
                    report["cold_precompiled_build_samples_ms"] = cold_samples
                    report["cold_precompiled_build_ms"] = {
                        label: statistics.median(samples) for label, samples in cold_samples.items()
                    }
                build_samples = {label: [] for label in commands}
                orders = measurement_orders(commands)
                for round_index in range(options.build_rounds):
                    for label in orders[round_index % len(orders)]:
                        binaries[label].unlink(missing_ok=True)
                        started = time.perf_counter_ns()
                        build_env = precompiled_envs.get(label, env)
                        subprocess.run(commands[label], check=True, env=build_env)
                        elapsed = time.perf_counter_ns() - started
                        build_samples[label].append(elapsed / 1_000_000)
                if any(sha256_file(path) != source_digests[label]
                       for label, path in source_inputs.items()):
                    raise RuntimeError(f"benchmark source changed while building {source}")
                if options.lua:
                    binaries["lua"] = (options.lua, binaries.get("lua", source_inputs["lua"]))
                provenance = {
                    "source_sha256": source_digests,
                    "executable_sha256": {label: sha256_file(path[0] if isinstance(path, tuple) else path)
                                          for label, path in binaries.items()},
                }
                if options.luac:
                    provenance["lua_bytecode_sha256"] = sha256_file(binaries["lua"][1])
                if check_samples:
                    provenance["check_samples_ms"] = check_samples
                    provenance["check_ms"] = {label: statistics.median(samples)
                                              for label, samples in check_samples.items()}
                built[source] = (binaries, build_samples, provenance)
            binaries, build_samples, provenance = built[source]
            run = measure(binaries, args, expected, options.rounds, env,
                          timeout=120 if published else 30, warmups=options.warmups)
            run.update(provenance)
            run["build_samples_ms"] = build_samples
            run["build_ms"] = {label: statistics.median(samples)
                               for label, samples in build_samples.items()}
            if options.build_rounds > 1 and (comparison := compare_kyna_versions(build_samples)):
                run["paired_build_vs_baseline_kyna"] = comparison
            if source == "game_sim":
                actors, ticks = map(int, args)
                run["scenario"] = {"actors": actors, "ticks": ticks, "cells": 4096,
                                   "actor_updates": actors * ticks}
            report["workloads"][name] = run
            times = run["median_ms"]
            line = f"{name:16} Kyna {times['kyna']:8.3f} ms"
            if "precompiled_kyna" in times:
                line += f"   Kyna with precompiled runtime {times['precompiled_kyna']:8.3f} ms"
            if "cpp" in times:
                line += f"   C++ {times['cpp']:8.3f} ms"
            for label in ("rust", "lua"):
                if label in times:
                    line += f"   {label} {times[label]:8.3f} ms"
            print(line, flush=True)
    options.output.parent.mkdir(parents=True, exist_ok=True)
    options.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
