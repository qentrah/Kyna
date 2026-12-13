"""Compile a single implementation against its fixed contract without Cargo."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
TESTS = ROOT / "tests/units"


def fingerprints(name, src):
    def digest(path):
        return hashlib.sha256(path.read_text(encoding="utf-8").encode()).hexdigest()
    return dict(sha256=digest(src), contractSha256=digest(TESTS / f"{name}.rs"),
                harnessSha256=digest(TESTS / "measure.rs"))


def validate(rules, selected=None, replacement=None):
    units = rules["isolatedUnits"]
    if selected is None and set(units) != {p.stem for p in TESTS.glob("*.rs")} - {"measure"}:
        raise ValueError("Each isolated unit needs exactly one contract")
    for name in ([selected] if selected else units):
        spec = units[name]
        if not name.isidentifier() or not (TESTS / f"{name}.rs").is_file():
            raise ValueError(f"Missing or invalid contract for {name}")
        owner = spec["owner"]
        if owner not in rules["workspaceDependencies"]:
            raise ValueError(f"Unknown owner for {name}")
        root = ROOT / "crates" / owner
        for key in ("source", "parent"):
            path = (root / spec[key]).resolve()
            # Parent and sibling files are only required for a full registry audit.
            required = selected is None or (key == "source" and replacement is None)
            if not path.is_relative_to(root / "src") or (required and not path.is_file()):
                raise ValueError(f"Invalid {key} for {name}")
        if spec["source"] == spec["parent"] or not spec["contract"].strip():
            raise ValueError(f"Missing boundary for {name}")


def check_inputs(depfile, expected):
    # All inputs have fixed, space-free names inside the temporary directory.
    lines = depfile.read_text().splitlines()
    files = set(lines[0].partition(": ")[2].split())
    if files != expected or any(line.startswith("# env-dep:") for line in lines):
        raise ValueError(f"Unexpected unit build inputs in {lines}")


def verify(name, rules, bench=False, replacement=None):
    spec = rules["isolatedUnits"][name]
    src = replacement or ROOT / "crates" / spec["owner"] / spec["source"]
    if len(src.read_text().splitlines()) > rules["maxUnitLines"]:
        raise ValueError(f"Split {name} by responsibility")
    print(f"Testing {name} in isolation", flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        dest = Path(tmp)
        shutil.copyfile(src, dest / "unit.rs")
        shutil.copyfile(TESTS / f"{name}.rs", dest / "contract.rs")
        exe = dest / ("run.exe" if platform.system() == "Windows" else "run")
        cmd = ["rustc", "--edition=2021", "-Dwarnings", "-Funsafe-code", "contract.rs", "-o", exe.name]
        deps = dest / "deps.d"
        inputs = {"contract.rs", "unit.rs"}
        subprocess.run([*cmd, "--test", "--emit=link,dep-info=deps.d"], cwd=dest, check=True)
        check_inputs(deps, inputs)
        listing = subprocess.check_output([exe, "--list"], cwd=dest, text=True)
        if ": test" not in listing:
            raise ValueError(f"No tests for {name}")
        subprocess.run([exe, "--include-ignored"], cwd=dest, check=True)
        shutil.copyfile(TESTS / "measure.rs", dest / "measure.rs")
        emit = "link" if bench else "metadata"
        subprocess.run([*cmd, "-O", f"--emit={emit},dep-info=deps.d"], cwd=dest, check=True)
        check_inputs(deps, inputs | {"measure.rs"})
        if not bench:
            return
        cases = {}
        for run in range(10):
            output = subprocess.check_output([exe], cwd=dest, text=True)
            for line in output.splitlines():
                label, count, ns = line.split("\t")
                if run:
                    case = cases.setdefault(label, dict(iterations=int(count), samplesNs=[]))
                    case["samplesNs"].append(int(ns) / int(count))
        if not cases or any(len(c["samplesNs"]) != 9 for c in cases.values()):
            raise ValueError("Incomplete benchmark")
        for label, case in cases.items():
            case["medianNs"] = statistics.median(case["samplesNs"])
            print(f"{label}: {case['medianNs']:.2f} ns/op")
        return dict(**fingerprints(name, src), cases=cases)


if __name__ == "__main__":
    rules = json.loads((ROOT / "rules.json").read_text())
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unit", choices=rules["isolatedUnits"])
    parser.add_argument("--replace", type=Path, help="test a trusted local alternative")
    parser.add_argument("--bench", action="store_true")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if args.replace and not args.unit or args.output and not args.bench:
        parser.error("--replace requires --unit and --output requires --bench")
    if args.replace and not args.replace.is_file():
        parser.error("Replacement file does not exist")
    if args.unit and args.output and args.output.resolve() == ROOT / "docs/performance/units.json":
        parser.error("Write focused results to a separate path, or omit --unit for the full report")
    validate(rules, args.unit, args.replace)
    selected = [args.unit] if args.unit else rules["isolatedUnits"]
    results = {k: verify(k, rules, args.bench, args.replace) for k in selected}
    if args.output:
        data = dict(system=platform.system(), arch=platform.machine(), units=results,
                    rustc=subprocess.check_output(["rustc", "-V"], text=True).strip())
        args.output.write_text(json.dumps(data, indent=2) + "\n")
