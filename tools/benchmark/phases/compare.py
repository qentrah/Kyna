"""Compare public checking, source-to-executable builds and executable-only runtime."""
import argparse
import hashlib
import itertools
import json
import os
import platform
import subprocess
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROGRAMS = HERE.parent / "programs"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command):
    start = time.perf_counter_ns()
    result = subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True,
                            timeout=300, cwd=ROOT)
    return (time.perf_counter_ns() - start) / 1e6, result.stdout.strip()


def compare(ky, tmp):
    go = HERE / "primes.go"
    rust = PROGRAMS / "primes.rs"
    kyna = PROGRAMS / "primes.kyna"
    types = PROGRAMS / "type_heavy.kyna"
    rust_types = types.with_suffix(".rs")
    sources = [go, rust, kyna, types, rust_types, *sorted((PROGRAMS/"type_heavy_modules").glob("*"))]
    report = dict(revision=run(["git", "rev-parse", "HEAD"])[1],
                  platform=platform.platform(), cli_sha256=digest(ky),
                  versions=[run(c)[1] for c in (["rustc", "-Vv"], ["go", "version"])],
                  precompile_runtime=os.getenv("KYNA_PRECOMPILE_RUNTIME", "unset"),
                  sources={str(p.relative_to(ROOT)): digest(p) for p in sources}, samples=[])
    # Verify the type-check fixtures represent the same successful computation.
    for name, cmd in [("Kyna", [ky, "build", types]), ("Rust", ["rustc", rust_types])]:
        exe = tmp / name
        run([*cmd, "-o", exe])
        if run([exe])[1] != "36":
            raise ValueError(f"{name} type-heavy fixture returned the wrong sum")
    orders = list(itertools.permutations(["Kyna", "Rust", "Go"]))
    for index, order in enumerate([orders[0], *orders]):
        for name in (["Kyna", "Rust"] if index % 2 else ["Rust", "Kyna"]):
            command = ([ky, "check", types] if name == "Kyna" else
                       ["rustc", "--emit=metadata", rust_types, "-o", tmp/"types.rmeta"])
            elapsed, _ = run(command)
            if index:
                report["samples"].append(dict(phase="check", language=name, round=index, ms=elapsed))
        for name in order:
            exe = tmp / name
            exe.unlink(missing_ok=True)
            # Make Go recompile the application on each run while retaining its standard library cache.
            go_source = tmp / "primes.go"
            go_source.write_bytes(go.read_bytes()+f"\n// {tmp.name} round {index}\n".encode())
            command = {"Kyna": [ky, "build", kyna], "Rust": ["rustc", "-C", "opt-level=2",
                       "-C", "lto=off", "-C", "embed-bitcode=no", "-C", "panic=abort", rust]}
            build = (["go", "build", "-o", exe, go_source] if name == "Go" else
                     [*command[name], "-o", exe])
            build_ms, _ = run(build)
            exec_ms, result = run([exe])
            warm_ms, warm_result = run([exe])
            if result != "5133" or warm_result != result:
                raise ValueError(f"{name} returned {result!r}")
            if index:
                for phase, elapsed in [("build", build_ms), ("first launch", exec_ms), ("repeat launch", warm_ms)]:
                    report["samples"].append(dict(phase=phase, language=name, round=index, ms=elapsed))
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        report = compare(args.cli.resolve(), Path(directory))
    args.output.write_text(json.dumps(report, indent=2)+"\n")
