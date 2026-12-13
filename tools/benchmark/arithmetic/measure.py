#!/usr/bin/env python3
"""Time one designated integer expression per iteration of a checksummed loop."""
import argparse
import hashlib
import json
import operator
import os
import platform
import shutil
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
OPERATIONS = {
    "add": ("+", operator.add),
    "subtract": ("-", operator.sub),
    "multiply": ("*", operator.mul),
    "remainder": ("%", operator.mod),
}


def reference(iterations, seed, operation):
    # Compute each operand directly instead of copying the measured loop's wrap logic.
    first = 256 + seed
    state = 0
    for i in range(iterations):
        left = first + i % (8192 - first)
        right = seed + ((state >> 19) & 1)
        state = (state + operation(left, right)) & 0xfffff
    return state


def build(directory, options, symbol):
    exe = ".exe" if os.name == "nt" else ""
    for extension in ("ky", "rs", "lua"):
        template = (HERE / f"kernel.{extension}.in").read_text()
        (directory / f"kernel.{extension}").write_text(template.replace("@OP@", symbol))
    kyna, rust = [directory / (lang + exe) for lang in ("kyna", "rust")]
    subprocess.run([options.ky, "build", directory / "kernel.ky", "-o", kyna], check=True)
    subprocess.run([options.rustc, "-C", "opt-level=2", directory / "kernel.rs", "-o", rust], check=True)
    commands = {"kyna": [kyna], "rust": [rust]}
    if not options.skip_lua:
        commands["lua"] = [options.lua, directory / "kernel.lua"]
    if options.zig:
        source = directory / "kernel.zig"
        expression = "@rem(left, right)" if symbol == "%" else f"left {symbol} right"
        source.write_text((HERE / "kernel.zig.in").read_text().replace("@EXPRESSION@", expression))
        zig = directory / ("zig-app" + exe)
        subprocess.run([options.zig, "build-exe", source, *options.zig_flags,
                        f"-femit-bin={zig}"], check=True)
        commands["zig"] = [zig]
    return commands


def run_once(command, iterations, seed, expected):
    start = time.perf_counter_ns()
    result = subprocess.run([*command, str(iterations), str(seed)], capture_output=True, check=True)
    elapsed_ms = (time.perf_counter_ns() - start) / 1_000_000
    if result.stdout.strip() != str(expected).encode():
        raise ValueError(f"{command} returned {result.stdout!r}, expected {expected}")
    return elapsed_ms


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", default="ky")
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--lua", default="lua")
    parser.add_argument("--skip-lua", action="store_true")
    parser.add_argument("--zig")
    parser.add_argument("--zig-target")
    parser.add_argument("--iterations", type=int, default=8_000_000)
    parser.add_argument("--seed", type=int, default=67)
    parser.add_argument("--rounds", type=int, default=6)
    parser.add_argument("--output", type=Path, required=True)
    options = parser.parse_args()
    if not 1 <= options.seed <= 126 or options.iterations < 1 or options.rounds < 1:
        parser.error("seed must be in 1..126, iterations and rounds must be positive")
    versions = {}
    tools = [("kyna", options.ky, "--version"), ("rust", options.rustc, "--version")]
    if not options.skip_lua:
        tools.append(("lua", options.lua, "-v"))
    options.zig_flags = ["-O", "ReleaseFast", "-fllvm", "-lc"]
    if options.zig_target:
        options.zig_flags.extend(["-target", options.zig_target, "-mcpu", "native"])
    if options.zig:
        tools.append(("zig", options.zig, "version"))
    for lang, binary, flag in tools:
        versions[lang] = subprocess.check_output([binary, flag], stderr=subprocess.STDOUT, text=True).strip()
    report = {
        "platform": platform.platform(), "versions": versions,
        "kyna_compiler_sha256": hashlib.sha256(Path(shutil.which(options.ky)).read_bytes()).hexdigest(),
        "rust_flags": ["-C", "opt-level=2"], "iterations": options.iterations,
        "seed": options.seed, "rounds": options.rounds, "warmups": 1,
        "unit": "evaluations of the designated integer expression per second of process wall time",
        "expected_checksums": {}, "results": {},
    }
    if options.zig:
        report["zig_flags"] = options.zig_flags
    report["templates_sha256"] = {
        path.name: hashlib.sha256(path.read_bytes()).hexdigest()
        for path in sorted(HERE.glob("kernel.*.in"))
    }
    with tempfile.TemporaryDirectory() as temporary:
        programs = {}
        for name, (symbol, function) in OPERATIONS.items():
            folder = Path(temporary) / name
            folder.mkdir()
            programs[name] = build(folder, options, symbol)
            report["expected_checksums"][name] = reference(options.iterations, options.seed, function)
        for name, commands in programs.items():
            samples = {lang: [] for lang in commands}
            languages = list(commands)
            for round_id in range(-1, options.rounds):
                offset = max(0, round_id) % len(languages)
                for lang in languages[offset:] + languages[:offset]:
                    ms = run_once(commands[lang], options.iterations, options.seed, report["expected_checksums"][name])
                    if round_id >= 0:
                        samples[lang].append(ms)
            report["results"][name] = {}
            for lang, timings in samples.items():
                median_ms = statistics.median(timings)
                report["results"][name][lang] = {
                    "samples_ms": timings, "median_ms": median_ms,
                    "million_ops_per_second": options.iterations / (1000 * median_ms),
                    "billion_ops_per_second": options.iterations / (1_000_000 * median_ms),
                }
    options.output.parent.mkdir(parents=True, exist_ok=True)
    options.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
