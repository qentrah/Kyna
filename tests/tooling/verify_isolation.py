"""Check Cargo boundaries and compile the runtime without compiler sources."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]


def check_graph(allowed):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"], cwd=ROOT))
    packages = {p["name"]: p for p in metadata["packages"]}
    if set(packages) != set(allowed):
        raise ValueError(f"Review workspace rules for {set(packages) ^ set(allowed)}")
    for name, package in packages.items():
        for dep in package["dependencies"]:
            if dep.get("path") and dep["name"] not in allowed[name]:
                raise ValueError(f"Forbidden dependency {name} -> {dep['name']}")


def check_runtime(hosts):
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
        for name in ["kyna-runtime", *hosts]:
            src = ROOT / "crates" / name
            shutil.copytree(src / "src", dest / "crates" / name / "src")
            shutil.copyfile(src / "Cargo.toml", dest / "crates" / name / "Cargo.toml")
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
        for features in ([], ["--features", "interactive"], ["--features", "interactive-gui"],
                         ["--all-features"]):
            subprocess.run(["cargo", "check", "--offline", "--target-dir", target,
                            "-p", "kyna-runtime", "--no-default-features", *features],
                           cwd=dest, check=True)


def main():
    rules = json.loads((ROOT / "rules.json").read_text())
    check_graph(rules["workspaceDependencies"])
    adapters = ROOT / rules["adapterDirectory"]
    for source in adapters.rglob("*.rs"):
        if len(source.read_text().splitlines()) > rules["maxAdapterLines"]:
            raise ValueError(f"Split {source.name} by responsibility")
    check_runtime(rules["workspaceDependencies"]["kyna-runtime"])
    print("Workspace dependencies and isolated runtime feature combinations passed")


if __name__ == "__main__":
    main()
