"""Stage a relocatable Rust compiler/SDK or the native applications it produced."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from portable_runtime import digest

ROOT = Path(__file__).resolve().parents[2]
SUFFIX = ".exe" if os.name == "nt" else ""


def licenses(out, *, manifest):
    host = next(line.removeprefix("host: ") for line in subprocess.check_output(
        ["rustc", "-vV"], text=True).splitlines() if line.startswith("host: "))
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", host, "--manifest-path", manifest],
        cwd=ROOT, text=True,
    ))
    index = []
    for package in metadata["packages"]:
        if not package["source"]:
            continue
        source = Path(package["manifest_path"]).parent
        name = f'{package["name"]}-{package["version"]}'
        entry = {"package": name, "license": package["license"], "files": []}
        paths = {item for item in source.iterdir() if item.name.lower().startswith(
            ("license", "licence", "notice", "copying", "copyright")
        )}
        if package.get("license_file"):
            paths.add(source / package["license_file"])
        for item in sorted(paths):
            files = sorted(item.rglob("*")) if item.is_dir() else [item]
            for file in files:
                if file.is_file():
                    relative = file.relative_to(source)
                    target = out / name / relative
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(file, target)
                    entry["files"].append(relative.as_posix())
        index.append(entry)
    out.mkdir(parents=True, exist_ok=True)
    (out / "dependencies.json").write_text(json.dumps(index, indent=2) + "\n")
    shutil.copyfile(ROOT / "LICENSE", out / "Kyna.txt")


def inventory(stage, executables):
    record = {"schema": "kyna.runtime-inventory/v1", "binaries": [
        {"path": path.relative_to(stage).as_posix(), "sha256": digest(path)}
        for path in executables
    ]}
    (stage / "runtime-inventory.json").write_text(json.dumps(record, indent=2) + "\n")


def stage_cli(stage, cli):
    binaries = stage / "bin"
    binaries.mkdir()
    copies = [binaries / (name + SUFFIX) for name in ("ky", "kyna")]
    for path in copies:
        shutil.copy2(cli, path)
    sdk = stage / "share/kyna/sdk"
    sdk.mkdir(parents=True)
    for name in ("crates", "templates", "examples", "tests/rust_native"):
        shutil.copytree(ROOT / name, sdk / name, ignore=shutil.ignore_patterns("__pycache__", "target", "*.kyc", ".kyna"))
    for name in ("Cargo.toml", "Cargo.lock", "LICENSE", "install.sh", "install.ps1"):
        shutil.copyfile(ROOT / name, sdk / name)
    licenses(stage / "licenses", manifest=ROOT / "Cargo.toml")
    inventory(stage, copies)
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        repl = subprocess.run(
            [copies[0], "repl", "--no-interactive"], cwd=work, text=True, capture_output=True,
            input='fn done(): void { print("timer delivered"); guiQuit(); }\n'
                  'var timer = guiAfter(0, done);\nguiRun();\n:quit\n',
            timeout=30, check=True,
        )
        if "timer delivered" not in repl.stdout or repl.stderr:
            raise RuntimeError(f"installed compiler GUI callback failed: {repl.stderr or repl.stdout}")
        subprocess.run([copies[0], "new", "sample", "--template", "minimal", "--no-git"], cwd=work, check=True)
        exe = work / ("hello" + SUFFIX)
        subprocess.run([copies[1], "build", "-o", exe], cwd=work / "sample", check=True)
        if subprocess.check_output([exe], cwd=work, text=True) != "Hello, Kyna\n":
            raise RuntimeError("installed compiler produced an incorrect executable")
        subprocess.run(["cargo", "test", "--locked", "-p", "kyna-sdk", "--test", "host_session"], cwd=sdk, check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": str(ROOT / "target")})


def stage_apps(stage, cli):
    assets = stage / "examples/native/apps"
    assets.mkdir(parents=True)
    shutil.copyfile(ROOT / "examples/native/apps/tetrahedron.off", assets / "tetrahedron.off")
    executables = []
    expected = {
        "gui_smoke": "GUI callback delivered",
        "hull": "[[0,0],[100,0],[100,100],[0,100]]",
        "mesh": "0.166667",
        "regression": "[9,11]",
    }
    for name, marker in expected.items():
        path = stage / (name + SUFFIX)
        source = ROOT / f"examples/native/apps/{name}.ky"
        subprocess.run([cli, "build", source, "-o", path], cwd=ROOT, check=True)
        # Framebuffer-backed hosts run the same GUI executable as developers.
        output = subprocess.check_output([path], cwd=stage, text=True, timeout=90)
        if marker not in output.replace(", ", ","):
            raise RuntimeError(f"{name} output mismatch: {output!r}")
        executables.append(path)
    licenses(stage / "licenses", manifest=ROOT / "Cargo.toml")
    inventory(stage, executables)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("cli", "apps"))
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    target = args.output.resolve()
    target.mkdir()
    cli = ROOT / "target/release" / ("ky" + SUFFIX)
    os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target")
    (stage_cli if args.kind == "cli" else stage_apps)(target, cli)


if __name__ == "__main__":
    main()
