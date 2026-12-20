"""Run the checked native fixtures against their available language peers."""
import argparse
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile

from compare_cpp import PROGRAMS, ROOT, measure, sha256_file
from compare_zig import CASES


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--zig", default="zig")
    parser.add_argument("--zig-target")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    commands = {"kyna": str(args.ky.resolve()), "rust": "rustc", "cpp": "c++", "zig": args.zig}
    flags = {"kyna": ["build"], "rust": ["-C", "opt-level=2"],
             "cpp": ["-std=c++17", "-O2"], "zig": ["build-exe", "-O", "ReleaseFast", "-fllvm", "-lc"]}
    if args.zig_target:
        flags["zig"] += ["-target", args.zig_target, "-mcpu", "native"]
    versions = {k: subprocess.check_output([v, "version" if k == "zig" else "--version"],
                                           text=True).splitlines()[0] for k, v in commands.items()}
    env = os.environ.copy()
    env.pop("KYNA_DIAGNOSTIC_FORMAT", None)
    env.pop("KYNA_PRECOMPILE_RUNTIME", None)
    report = dict(platform=platform.platform(), versions=versions, flags=flags,
                  ky_sha256=sha256_file(args.ky), rounds=16, warmups=2, workloads={})
    with tempfile.TemporaryDirectory() as tmp:
        for name, cases in CASES.items():
            binaries, sources = {}, {}
            languages = {"kyna": "ky", "zig": "zig"}
            if name != "range_append":
                languages.update(rust="rs", cpp="cpp")
            for lang, ext in languages.items():
                source = PROGRAMS / "native" / f"{name}.{ext}"
                output = Path(tmp) / f"{name}-{lang}"
                target = [f"-femit-bin={output}"] if lang == "zig" else ["-o", output]
                subprocess.run([commands[lang], *flags[lang], source, *target], check=True, env=env)
                binaries[lang] = output
                sources[lang] = sha256_file(source)
            results = [measure(binaries, inputs, expected, report["rounds"], env,
                               warmups=report["warmups"]) for inputs, expected in cases]
            report["workloads"][name] = dict(source_sha256=sources, cases=results,
                binary_sha256={k: sha256_file(v) for k, v in binaries.items()})
            print(name, [row["median_ms"] for row in results], flush=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
