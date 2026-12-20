#!/usr/bin/env python3
"""ky-vs-Rust benchmark harness.

Compiles identical workloads written once in this language and once in Rust,
and reports per-program median wall-clock times. In run mode the ratio compares
Kyna build-and-run time with execution of the prebuilt Rust binary.

A "benchmark" is a same-stem pair under `--programs`:
    primes.kyna        (workload in this language)
    primes.rs         (identical workload in Rust)

Both must print identical stdout so the harness can cross-check correctness;
mismatched output is reported as a failure, not silently trusted.

Unpaired programs require a same-stem .expected file with the expected stdout.

Usage:
    python3 tools/benchmark/run_benchmark.py [--ky PATH] [--programs DIR]
                                             [--reps N] [--threshold RATIO]
                                             [--compiler rustc]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import pathlib
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time


def median(values: list[float]) -> float:
    return statistics.median(values)


def expected_output(source: pathlib.Path) -> str:
    path = source.with_suffix(".expected")
    try:
        return path.read_text(encoding="utf-8").strip()
    except (OSError, UnicodeError) as error:
        raise RuntimeError(f"missing output oracle or unreadable independent reference {path.name}: {error}") from error


def measure(binary: str, source: pathlib.Path, reps: int, root: pathlib.Path,
            warmups: int = 2, metrics: bool = False, check: bool = False, reference: str | None = None) -> dict:
    """Run `binary source` `reps` times, returning wall-clock seconds per run."""
    timings: list[float] = []
    memory: list[int | None] = []
    phases: list[dict] = []
    expected = None
    with tempfile.TemporaryDirectory(prefix="kyna-sample-") as tmp:
        metric_path = pathlib.Path(tmp) / "phases.json"
        rss_path = pathlib.Path(tmp) / "rss.txt"
        for index in range(warmups + reps):
            command = [binary, str(source)]
            if check:
                command.insert(1, "check")
            if metrics:
                metric_path.unlink(missing_ok=True)
                command += ["--metrics-file", str(metric_path)]
            rss_supported = pathlib.Path("/usr/bin/time").is_file() and sys.platform in {"darwin", "linux"}
            if rss_supported:
                command = ["/usr/bin/time", "-l" if sys.platform == "darwin" else "-v",
                           "-o", str(rss_path), *command]
            start = time.perf_counter_ns()
            result = subprocess.run(command, cwd=root, capture_output=True, text=True)
            elapsed = (time.perf_counter_ns() - start) / 1e9
            if result.returncode != 0:
                raise RuntimeError(f"{source.name} exited {result.returncode}: {result.stderr.strip()}")
            if not check and reference is not None and result.stdout.strip() != reference:
                raise RuntimeError(f"{source.name} output mismatch during repetition")
            if expected is None:
                expected = result.stdout
            elif result.stdout != expected:
                raise RuntimeError(f"{source.name} output changed between repetitions")
            if index < warmups:
                continue
            timings.append(elapsed)
            peak = None
            if rss_supported:
                raw = rss_path.read_text()
                match = re.search(r"(\d+)\s+maximum resident set size", raw) if sys.platform == "darwin" else re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", raw)
                if match:
                    peak = int(match.group(1)) * (1 if sys.platform == "darwin" else 1024)
            memory.append(peak)
            if metrics:
                payload = json.loads(metric_path.read_text())
                if payload.get("schema") != "kyna.metrics/v1":
                    raise RuntimeError("unsupported phase metrics schema")
                phases.append(payload)
    return {"wall_seconds": timings, "median_seconds": median(timings),
            "peak_rss_bytes": memory, "phases": phases}


def run_once(binary: str, source: pathlib.Path, root: pathlib.Path, check: bool = False) -> str:
    result = subprocess.run(
        [binary, "check", str(source)] if check else [binary, str(source)],
        cwd=root,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(f"{source.name} exited {result.returncode}: {result.stderr.strip()}")
    return result.stdout.strip()


def compile_rust(source: pathlib.Path, compiler: str, workdir: pathlib.Path) -> pathlib.Path:
    binary = workdir / (source.stem + (".exe" if os.name == "nt" else ""))
    result = subprocess.run(
        [compiler, "-O", "--edition=2021", str(source), "-o", str(binary)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if result.returncode != 0:
        raise RuntimeError(f"failed to compile {source.name}: {result.stderr.strip()}")
    return binary


def workload_fingerprint(source: pathlib.Path, rust: pathlib.Path | None) -> str:
    """Hash the workload, its relative source imports, and the Rust oracle."""
    digest = hashlib.sha256()
    pending = [source]
    visited = set()
    while pending:
        path = pending.pop().resolve()
        if path in visited:
            continue
        visited.add(path)
        data = path.read_bytes()
        digest.update(path.relative_to(source.parent.resolve()).as_posix().encode())
        digest.update(b"\0" + data + b"\0")
        # Benchmark modules use literal relative paths, with either import spelling.
        for imported in re.findall(r'(?:\bimport(?:\s+type)?\s+|\bfrom\s+)"([^"\n]+)"', data.decode()):
            if imported.startswith('.'):
                pending.append(path.parent / imported)
    if rust:
        digest.update(rust.name.encode() + b"\0" + rust.read_bytes())
    return digest.hexdigest()


def compare_baseline(report: dict, baseline: dict, limit_percent: float) -> list[dict]:
    """Compare matching inputs/configurations, independently of the Rust ratio."""
    if not math.isfinite(limit_percent) or limit_percent < 0:
        raise ValueError('regression limit must be finite and nonnegative')
    for key in ('schema', 'platform', 'architecture', 'build_configuration', 'mode'):
        if report.get(key) != baseline.get(key) or key not in baseline:
            raise ValueError(f"baseline {key} does not match this run")
    previous = {item['name']: item for item in baseline['workloads']}
    comparisons = []
    for current in report['workloads']:
        old = previous.get(current['name'])
        if old is None or old.get('source_sha256') != current.get('source_sha256'):
            raise ValueError(f"baseline input does not match {current['name']}")
        if current.get('output_sha256') != old.get('output_sha256'):
            raise ValueError(f"baseline result does not match {current['name']}")
        if 'error' in current or 'error' in old:
            raise ValueError(f"cannot compare failed workload {current['name']}")
        original = old['kyna']['median_seconds']
        measured = current['kyna']['median_seconds']
        if not math.isfinite(original) or not math.isfinite(measured) or original <= 0 or measured <= 0:
            raise ValueError(f"invalid timing for {current['name']}")
        change = (measured / original - 1) * 100
        comparisons.append({'name':current['name'], 'change_percent':change,
                            'regressed':change > limit_percent})
    return comparisons


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", help="path to the ky binary (default: repo target/release/ky)")
    parser.add_argument("--programs", default=str(pathlib.Path(__file__).resolve().parent / "programs"))
    parser.add_argument("--reps", type=int, default=10)
    parser.add_argument("--warmups", type=int, default=2)
    parser.add_argument("--json-output", type=pathlib.Path)
    parser.add_argument("--phase-metrics", action="store_true")
    parser.add_argument("--baseline-report", type=pathlib.Path)
    parser.add_argument("--max-regression-percent", type=float, default=20.0)
    parser.add_argument("--check", action="store_true", help="measure repeated checking without execution")
    parser.add_argument("--threshold", type=float, default=50.0,
                        help="warn when ky/rust ratio exceeds this value")
    parser.add_argument("--compiler", default="rustc")
    parser.add_argument("--fail-on-regression", action="store_true",
                        help="return a non-zero exit code when a ratio exceeds --threshold")
    args = parser.parse_args()
    if args.reps < 1 or args.warmups < 0 or not math.isfinite(args.max_regression_percent) or args.max_regression_percent < 0:
        parser.error("--reps must be positive; --warmups and finite --max-regression-percent must be nonnegative")

    repo_root = pathlib.Path(__file__).resolve().parents[2]
    ky = (pathlib.Path(args.ky) if args.ky else repo_root / "target/release" / ("ky.exe" if os.name == "nt" else "ky")).resolve()
    if not ky.is_file():
        print(f"error: ky binary not found at {ky}", file=sys.stderr)
        return 2

    programs_dir = pathlib.Path(args.programs)
    pairs: list[tuple[pathlib.Path, pathlib.Path | None]] = []
    for kyna in sorted(programs_dir.glob("*.kyna")):
        rust = programs_dir / (kyna.stem + ".rs")
        pairs.append((kyna.resolve(), rust.resolve() if rust.is_file() else None))
    if not pairs:
        print(f"error: no .kyna workloads found under {programs_dir}", file=sys.stderr)
        return 2

    def command_text(command):
        result = subprocess.run(command, cwd=repo_root, capture_output=True, text=True)
        return result.stdout.strip() if result.returncode == 0 else None

    report = {"schema": "kyna.benchmark/v1", "mode": "check" if args.check else "run", "commit": command_text(["git", "rev-parse", "HEAD"]),
              "dirty": bool(command_text(["git", "status", "--porcelain"])),
              "platform": platform.platform(), "architecture": platform.machine(),
              "python": platform.python_version(),
              "rust_compiler": command_text([args.compiler, "--version"]),
              "build_configuration": ky.parent.name,
              "binary_sha256": hashlib.sha256(ky.read_bytes()).hexdigest(),
              "binary_bytes": ky.stat().st_size, "repetitions": args.reps,
              "warmups": args.warmups, "phase_metrics": args.phase_metrics,
              "command": "check" if args.check else "run", "cache_policy": "warmups reuse export caches",
              "measurement": "process wall time including launcher; per-process peak RSS",
              "timed_phases": {"kyna": "check" if args.check else "build_and_run",
                               "rust": None if args.check else "run_prebuilt"},
              "workloads": []}

    with tempfile.TemporaryDirectory(prefix="kyna-bench-") as tmp:
        workdir = pathlib.Path(tmp)
        kyna_column = "ky check (ms)" if args.check else "ky build+run (ms)"
        print(f"{'program':<18}{kyna_column:>18}{'rust run (ms)':>15}{'ratio':>10}  verdict")
        print("-" * 74)
        errored = False
        regressed = False
        for kyna, rust in pairs:
            try:
                compile_start = time.perf_counter()
                rust_binary = compile_rust(rust, args.compiler, workdir) if rust else None
                rust_compile_seconds = time.perf_counter() - compile_start if rust_binary else None
                kyma_out = run_once(str(ky), kyna, repo_root, False)
                rust_out = run_once(str(rust_binary), rust, workdir) if rust else expected_output(kyna)
                if kyma_out != rust_out:
                    print(f"{kyna.stem:<18}OUTPUT MISMATCH (ky={kyma_out!r}, reference={rust_out!r})")
                    report["workloads"].append({"name": kyna.stem, "source_sha256": workload_fingerprint(kyna, rust), "error": "output mismatch"})
                    errored = True
                    continue

                kyma_times = measure(str(ky), kyna, args.reps, repo_root, args.warmups, args.phase_metrics, args.check, rust_out)
                rust_times = measure(str(rust_binary), rust, args.reps, workdir, args.warmups, reference=rust_out) if rust and not args.check else None
                report["workloads"].append({"name": kyna.stem,
                    "source_sha256": workload_fingerprint(kyna, rust),
                    "output_sha256": hashlib.sha256(kyma_out.encode()).hexdigest(),
                    "kyna": kyma_times, "rust": rust_times,
                    "rust_compile_seconds": rust_compile_seconds,
                    "rust_binary_bytes": rust_binary.stat().st_size if rust_binary else None})
                kyma_ms = kyma_times["median_seconds"] * 1e3
                rust_ms = rust_times["median_seconds"] * 1e3 if rust_times else 0
                ratio = kyma_ms / rust_ms if rust_ms > 0 else 0
                if ratio > args.threshold:
                    regressed = True
                verdict = "RATIO ABOVE THRESHOLD" if ratio > args.threshold else "ok"
                if rust_times:
                    print(f"{kyna.stem:<18}{kyma_ms:>18.2f}{rust_ms:>15.2f}{ratio:>10.2f}  {verdict}")
                else:
                    print(f"{kyna.stem:<18}{kyma_ms:>18.2f}{'—':>15}{'—':>10}  {verdict}")
            except RuntimeError as exc:
                print(f"{kyna.stem:<18}ERROR: {exc}")
                report["workloads"].append({"name": kyna.stem, "source_sha256": workload_fingerprint(kyna, rust), "error": str(exc)})
                errored = True
        print("-" * 74)
        if args.baseline_report:
            try:
                report['baseline_comparison'] = compare_baseline(
                    report, json.loads(args.baseline_report.read_text()), args.max_regression_percent)
                for comparison in report['baseline_comparison']:
                    print(f"{comparison['name']}: {comparison['change_percent']:+.1f}% versus baseline")
                regressed = regressed or any(item['regressed'] for item in report['baseline_comparison'])
            except (ValueError, KeyError, OSError) as error:
                print(f"baseline comparison failed: {error}", file=sys.stderr)
                errored = True
        if args.json_output:
            args.json_output.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
        if errored:
            print("one or more benchmarks errored", file=sys.stderr)
            return 1
        if regressed:
            summary = "one or more benchmarks exceeded the ratio threshold"
            if args.fail_on_regression:
                print(summary, file=sys.stderr)
                return 1
            print(summary + " (--fail-on-regression to fail)")
        else:
            print("all benchmarks passed")
        return 0


if __name__ == "__main__":
    raise SystemExit(main())
