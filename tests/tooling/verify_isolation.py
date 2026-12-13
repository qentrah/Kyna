"""Check Cargo boundaries and test isolated packages and their consumers."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from isolation_graph import impacted, validate_graph
from isolation_map import check_map
import verify_units

ROOT = Path(__file__).resolve().parents[2]


def check_graph(rules):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"], cwd=ROOT))
    validate_graph(rules, metadata, ROOT)


def isolated_tests(owner, packages, configurations):
    # Use fresh sources and the workspace lockfile. The subset has fewer
    # packages, so Cargo may prune the temporary lockfile while offline.
    with tempfile.TemporaryDirectory() as directory:
        dest = Path(directory)
        workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
        settings = "\n".join(f"{k} = {json.dumps(v)}" for k, v in workspace["package"].items())
        (dest / "Cargo.toml").write_text(
            '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n[workspace.package]\n'
            + settings + "\n")
        shutil.copyfile(ROOT / "Cargo.lock", dest / "Cargo.lock")
        for name in packages:
            src = ROOT / "crates" / name
            for directory in ("src", "tests"):
                if (src / directory).is_dir():
                    shutil.copytree(src / directory, dest / "crates" / name / directory)
            shutil.copyfile(src / "Cargo.toml", dest / "crates" / name / "Cargo.toml")
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
        for features in configurations:
            subprocess.run(["cargo", "test", "--offline", "--target-dir", target,
                            "-p", owner, "--no-default-features", *features],
                           cwd=dest, check=True)


def main():
    rules = json.loads((ROOT / "rules.json").read_text())
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--owner", choices=rules["workspaceDependencies"],
                        help="test this package first, then all consumers")
    parser.add_argument("--plan", action="store_true", help="check rules and print the test order")
    args = parser.parse_args()
    check_graph(rules)
    verify_units.validate(rules)
    check_map(rules)
    adapters = ROOT / rules["adapterDirectory"]
    if not adapters.is_dir():
        raise ValueError(f"Missing runtime adapters at {adapters}")
    for source in adapters.rglob("*.rs"):
        if len(source.read_text().splitlines()) > rules["maxAdapterLines"]:
            raise ValueError(f"Split {source.name} by responsibility")
    hosts = rules["workspaceDependencies"]["kyna-runtime"]
    if args.owner:
        order = impacted(rules, args.owner)
        print("Test order:", " -> ".join(order), flush=True)
    else:
        order = [*hosts, "kyna-runtime"]
        print("Standalone packages:", ", ".join(order), flush=True)
    if args.plan:
        return
    for key, spec in rules["isolatedUnits"].items():
        if not args.owner or spec["owner"] in order:
            verify_units.verify(key, rules)
    for name in order:
        if name in hosts:
            isolated_tests(name, [name], [[]])
        elif name == "kyna-runtime":
            features = [[], *[["--features", key] for key in rules["optionalHosts"]],
                        ["--all-features"]]
            isolated_tests(name, [name, *hosts], features)
        else:
            subprocess.run(["cargo", "test", "--locked", "-p", name, "--all-features"],
                           cwd=ROOT, check=True)
    print("Architecture and selected package tests passed")


if __name__ == "__main__":
    main()
