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


def validate(rules):
    units = rules["isolatedUnits"]
    if set(units) != {p.stem for p in TESTS.glob("*.rs")} - {"measure"}:
        raise ValueError("Each isolated unit needs exactly one contract")
    for name, spec in units.items():
        owner = spec["owner"]
        if owner not in rules["workspaceDependencies"]:
            raise ValueError(f"Unknown owner for {name}")
        root = ROOT / "crates" / owner
        for key in ("source", "parent"):
            path = (root / spec[key]).resolve()
            if not path.is_relative_to(root / "src") or not path.is_file():
                raise ValueError(f"Invalid {key} for {name}")
        if spec["source"] == spec["parent"] or not spec["contract"].strip():
            raise ValueError(f"Missing boundary for {name}")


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
        cmd = ["rustc", "--edition=2021", "-Dwarnings", "contract.rs", "-o", "run"]
        subprocess.run([*cmd, "--test"], cwd=dest, check=True)
        subprocess.run([str(dest / "run")], cwd=dest, check=True)
        if not bench:
            return
        shutil.copyfile(TESTS / "measure.rs", dest / "measure.rs")
        subprocess.run([*cmd, "-O"], cwd=dest, check=True)
        cases = {}
        for run in range(10):
            output = subprocess.check_output([str(dest / "run")], cwd=dest, text=True)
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
        return dict(sha256=hashlib.sha256(src.read_bytes()).hexdigest(), cases=cases)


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
    validate(rules)
    selected = [args.unit] if args.unit else rules["isolatedUnits"]
    results = {k: verify(k, rules, args.bench, args.replace) for k in selected}
    if args.output:
        data = dict(system=platform.system(), arch=platform.machine(), units=results,
                    rustc=subprocess.check_output(["rustc", "-V"], text=True).strip())
        args.output.write_text(json.dumps(data, indent=2) + "\n")
