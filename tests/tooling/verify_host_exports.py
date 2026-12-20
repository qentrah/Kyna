"""Verify host sources and feature selection through a freshly built CLI."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]


def packaged_sources(hosts):
    paths = [f"crates/{host}/{part}" for host in hosts for part in ("Cargo.toml", "src")]
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", *paths], cwd=ROOT)
    return {path.removeprefix("crates/"): ROOT / path
            for path in tracked.decode().split("\0") if path}


def check_export(project, sources, hosts, enabled):
    manifest = tomllib.loads((project / "Cargo.toml").read_text(encoding="utf-8"))
    dependencies = manifest["dependencies"]
    if set(dependencies) != hosts:
        raise ValueError(f"Unexpected packaged dependencies: {sorted(dependencies)}")
    for host, dep in dependencies.items():
        if dep.get("path") != host or dep.get("optional") is not True:
            raise ValueError(f"Expected an optional local dependency for {host}")
    defaults = manifest["features"]["default"]
    if sorted(defaults) != sorted(f"dep:{host}" for host in enabled):
        raise ValueError(f"Unexpected default features: {defaults}")
    actual = {p.relative_to(project).as_posix() for host in hosts
              for p in (project / host).rglob("*") if p.is_file()}
    if sources.keys() != actual:
        raise ValueError(f"Host file set changed: {sorted(sources.keys() ^ actual)}")
    for relative, source in sources.items():
        if source.read_bytes() != (project / relative).read_bytes():
            raise ValueError(f"Stale host source: {relative}")


def main(cli):
    hosts = set(json.loads((ROOT / "rules.json").read_text())["packagingInputs"]["kyna-compiler"])
    sources = packaged_sources(hosts)
    with tempfile.TemporaryDirectory() as tmp:
        for science in (False, True):
            for services in (False, True):
                enabled = {"kyna-gui"}
                code = 'var window = guiWindow("test", 640, 480);\n'
                if science:
                    enabled.add("kyna-science")
                    code += 'var model = mlTrain([[1.0,2.0]], [3.0,5.0]);\n'
                if services:
                    enabled.add("kyna-services")
                    code += 'var web = http.server();\n'
                stem = f"app-{int(science)}-{int(services)}"
                source = Path(tmp) / (stem + ".ky")
                source.write_text(code, encoding="utf-8")
                project = Path(tmp) / stem
                subprocess.run([cli, "build", source, "--gui-project", project],
                               cwd=tmp, check=True, timeout=60)
                check_export(project, sources, hosts, enabled)
                print(f"Verified {len(sources)} files with {sorted(enabled)}")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
