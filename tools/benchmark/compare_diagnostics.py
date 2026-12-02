#!/usr/bin/env python3
"""Report the phase at which each toolchain rejects representative type errors."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from compare_cpp import ROOT

CASES = {
    "wrong_assignment": {
        "kyna": ('var count: int = "bad";', "check"),
        "rust": ('fn main() { let _: i64 = "bad"; }', "check"),
        "lua": ('local count = "bad"', "accepted"),
    },
    "wrong_argument_count": {
        "kyna": ('fn value(x: int): int { return x; } print(value());', "check"),
        "rust": ('fn value(x: i64) -> i64 { x } fn main() { println!("{}", value()); }', "check"),
        "lua": ('local function value(x) return x end; print(value())', "accepted"),
    },
    "wrong_return_type": {
        "kyna": ('fn count(): int { return "bad"; } print(count());', "check"),
        "rust": ('fn count() -> i64 { "bad" } fn main() { println!("{}", count()); }', "check"),
        "lua": ('local function count() return "bad" end; print(count())', "accepted"),
    },
    "wrong_dynamic_value": {
        "kyna": ('var input: any = "bad"; var count: int = input; print(count + 1);', "run"),
        "rust": ('''use std::any::Any;
fn main() {
    let input: &dyn Any = &"bad";
    match input.downcast_ref::<i64>() {
        Some(count) => println!("{}", count + 1),
        None => { eprintln!("expected i64"); std::process::exit(1); }
    }
}''', "run"),
        "lua": ('local input = "bad"; print(input + 1)', "run"),
    },
}

# A failed command must report the intended error, rather than an unrelated
# parse error or toolchain failure that happens in the same phase.
DIAGNOSTIC_MARKERS = {
    "wrong_assignment": {"kyna": "expected int, found str", "rust": "E0308"},
    "wrong_argument_count": {"kyna": "expects 1 arguments, got 0", "rust": "E0061"},
    "wrong_return_type": {"kyna": "expected int, found str", "rust": "E0308"},
    "wrong_dynamic_value": {"kyna": "KRT2200", "rust": "expected i64", "lua": "attempt to add"},
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ky", type=Path, default=ROOT / "target/release/ky")
    parser.add_argument("--lua", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    ky = args.ky.resolve()
    lua = args.lua.resolve() if args.lua else None
    rustc = os.environ.get("RUSTC", "rustc")
    env = dict(os.environ, KYNA_DIAGNOSTIC_FORMAT="json")
    report = {"cases": {}, "cpp": {"status": "unmeasured", "reason": "no saved diagnostic runs supplied"}}

    def run(command):
        return subprocess.run(command, env=env, text=True, capture_output=True, timeout=30)

    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, languages in CASES.items():
            results = {}
            report["cases"][name] = results
            for language, (program, expected) in languages.items():
                if language == "lua" and lua is None:
                    continue
                extension = {"kyna": "ky", "rust": "rs", "lua": "lua"}[language]
                source = root / f"{name}.{extension}"
                source.write_text(program, encoding="utf-8")
                executable = root / (name + (".exe" if os.name == "nt" else ""))
                if language == "lua":
                    result = run([lua, source])
                    phase = "run"
                else:
                    check = [ky, "check", source] if language == "kyna" else [
                        rustc, "--emit=metadata", source, "-o", root / "test.rmeta"
                    ]
                    result = run(check)
                    phase = "check"
                    if result.returncode == 0:
                        build = [ky, "build", source, "-o", executable] if language == "kyna" else [
                            rustc, source, "-o", executable
                        ]
                        run(build).check_returncode()
                        result = run([executable])
                        phase = "run"
                actual = phase if result.returncode else "accepted"
                marker = DIAGNOSTIC_MARKERS[name].get(language)
                results[language] = {"expected": expected, "observed": actual,
                                     "diagnostic_matches": marker is None or marker in result.stderr,
                                     "exit_code": result.returncode, "diagnostic": result.stderr.strip()}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if any(result["expected"] != result["observed"] or not result["diagnostic_matches"]
           for case in report["cases"].values() for result in case.values()):
        raise SystemExit("A diagnostic differed from expectation. See the report.")


if __name__ == "__main__":
    main()
