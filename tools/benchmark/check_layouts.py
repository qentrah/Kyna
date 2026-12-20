"""Compare identical file layouts and function counts with fresh CLI invocations."""
import argparse
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]


def generate(work, language, split, invalid=False):
    rust = language == "rust"
    ext = "rs" if rust else "ky"
    entry = work / f"main.{ext}"
    declarations, calls = [], []
    for group in range(8):
        name = f"m{group}"
        functions = []
        for i in range(32):
            fn = f"f{group}_{i}"
            if rust:
                functions.append(f"pub fn {fn}(v:i64)->i64 {{ v + {i} }}")
            else:
                prefix = "export " if split else ""
                functions.append(f"{prefix}fn {fn}(v:int):int {{ return v + {i}; }}")
        if split:
            (work / f"{name}.{ext}").write_text("\n".join(functions))
            declarations.append(f"mod {name};" if rust else f'import "./{name}.ky" as {name};')
        else:
            declarations.extend(functions)
        arg = "false" if invalid and group == 0 else str(group + 1)
        scope = name + ("::" if rust else ".") if split else ""
        calls.append(f"{scope}f{group}_0({arg})")
    result = " + ".join(calls)
    declarations.append(f'fn main() {{ println!("{{}}", {result}); }}' if rust else f"print({result});")
    entry.write_text("\n".join(declarations))
    return entry


def measure(work, ky, language, split):
    src = generate(work, language, split)
    rust = language == "rust"
    exe = work / "app"
    check = (["rustc", "-Awarnings", "--emit=metadata", src, "-o", work / "result.rmeta"]
             if rust else [ky, "check", src])
    times = []
    for _ in range(7):
        start = time.perf_counter_ns()
        subprocess.run(check, check=True, capture_output=True)
        times.append((time.perf_counter_ns() - start) / 1e6)
    build = ["rustc", "-Awarnings", src] if rust else [ky, "build", src]
    subprocess.run([*build, "-o", exe], check=True)
    if subprocess.check_output([exe]).strip() != b"36":
        raise ValueError("invalid layout result")
    generate(work, language, split, True)
    if not rust:
        check.extend(["--diagnostic-format", "json"])
    bad = subprocess.run(check, capture_output=True)
    if not bad.returncode or (b"E0308" if rust else b"KSEM1202") not in bad.stderr:
        raise ValueError(bad.stderr)
    return {"first_check_ms": times[0], "repeat_ms": times[1:],
            "median_repeat_ms": statistics.median(times[1:])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rows = {}
    for split in (False, True):
        for lang in ("kyna", "rust"):
            with tempfile.TemporaryDirectory() as work:
                key = f"{lang}_{9 if split else 1}_files"
                rows[key] = measure(Path(work), args.ky.resolve(), lang, split)
                print(key, rows[key]["median_repeat_ms"])
    args.output.write_text(json.dumps({"functions": 256, "expected": 36, "checks": rows}, indent=2) + "\n")


if __name__ == "__main__":
    main()
