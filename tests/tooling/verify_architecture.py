"""Check the workspace ownership map and direct dependencies defined in rules.json."""
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
INCLUDE = re.compile(r'\binclude(?:_str|_bytes)?!\s*\(\s*"([^"]+)"')


def violations(root, rules, packages):
    owners = rules["crates"]
    names = {pkg["name"] for pkg in packages}
    for name in sorted(names ^ owners.keys()):
        yield f"{name} is missing from Cargo workspace or rules.json"
    for folder in rules["folders"]:
        if not (root / folder).is_dir():
            yield f"missing documented folder {folder}"
    for pkg in packages:
        name = pkg["name"]
        if name not in owners:
            continue
        allowed = set(owners[name]["may_depend_on"])
        for dep in allowed - names:
            yield f"{name} allows unknown crate {dep}"
        for dep in pkg["dependencies"]:
            if dep["name"] in names and dep["name"] not in allowed:
                yield f"{name} cannot depend on {dep['name']}"
        src = Path(pkg["manifest_path"]).parent / "src"
        for path in src.rglob("*"):
            if not path.is_file() or not path.name.endswith((".rs", ".rs.in")):
                continue
            for relative in INCLUDE.findall(path.read_text(encoding="utf-8")):
                target = (path.parent / relative).resolve()
                if target.is_relative_to(root / "crates") and not target.is_relative_to(src.parent):
                    yield f"{path.relative_to(root)} includes sibling source {relative}"


if __name__ == "__main__":
    rules = json.loads((ROOT / "rules.json").read_text())
    rules = {"crates": {name: {"may_depend_on": deps}
                        for name, deps in rules["workspaceDependencies"].items()},
             "folders": ["crates", "docs", "examples", "tools"]}
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"], cwd=ROOT))
    errors = list(violations(ROOT, rules, metadata["packages"]))
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"Verified {len(rules['crates'])} crate boundaries and documented folders")
