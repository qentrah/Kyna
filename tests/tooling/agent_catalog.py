"""Map tracked paths to owners. All links are relative to the repository."""
import json
from pathlib import Path
import subprocess

from isolation_graph import impacted

ROOT = Path(__file__).resolve().parents[2]
GUIDE = ROOT / "docs/agent-map.md"


def tracked():
    output = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT)
    return sorted(set(output.decode().split("\0")) - {""})


def matches_path(path, prefix):
    if prefix == "*.md":
        return "/" not in path and path.endswith(".md")
    return path.startswith(prefix) if prefix.endswith("/") else path == prefix


def owner_of(path, rules):
    policy = rules["agentMap"]
    parts = path.split("/")
    if parts[0] == "crates" and len(parts) > 2 and parts[1] in policy["owners"]:
        return parts[1]
    matches = [name for name, spec in policy["areas"].items()
               for prefix in spec["paths"]
               if matches_path(path, prefix)]
    if len(matches) > 1:
        raise ValueError(f"Ambiguous owner for {path}")
    if matches:
        return matches[0]
    raise ValueError(f"Unmapped path {path}. Register its owner in rules.json")


def catalog(rules, files):
    policy = rules["agentMap"]
    owners = policy["owners"]
    if set(owners) != set(rules["workspaceDependencies"]) or owners.keys() & policy["areas"].keys():
        raise ValueError("Agent ownership must match the workspace and have distinct names")
    contracts = {}
    for name, spec in rules["isolatedUnits"].items():
        src = f"crates/{spec['owner']}/{spec['source']}"
        if src in contracts:
            raise ValueError(f"Duplicate contract for {src}")
        contracts[src] = name
    rows = {}
    for path in files:
        owner = owner_of(path, rules)
        row = dict(owner=owner, path=path)
        if owner in owners:
            row.update(retest=impacted(rules, owner),
                       check=f"python3 -B tests/tooling/verify_isolation.py --owner {owner}")
        else:
            row["check"] = policy["areas"][owner]["check"]
        if path in contracts:
            key = contracts[path]
            row.update(unit=key, test=f"tests/units/{key}.rs",
                       parent=f"crates/{owner}/" + rules["isolatedUnits"][key]["parent"],
                       focus=f"python3 -B tests/tooling/verify_units.py --unit {key} --bench")
        rows[path] = row
    for src in contracts:
        if src not in rows or rows[src]["parent"] not in rows or rows[src]["test"] not in rows:
            raise ValueError(f"Stage the source, caller and test for {src}")
    return rows


def source_files(rows):
    return [p for p in rows if p.startswith("crates/") and "/src/" in p and p.endswith(".rs")]


def check_limits(rules, rows):
    previous = rules["legacySourceLimits"]
    limit = rules["sourceReviewLines"]
    sources = source_files(rows)
    if set(previous) - set(sources):
        raise ValueError("Remove limits for deleted files")
    for path in sources:
        size = len((ROOT / path).read_text(encoding="utf-8").splitlines())
        if size > previous.get(path, limit):
            raise ValueError(f"{path} exceeds its reviewed length. Extract a distinct decision.")
        if path in previous and size < previous[path]:
            raise ValueError(f"Lower the legacy limit for {path} or remove it at {limit} lines")


def load():
    rules = json.loads((ROOT / "rules.json").read_text(encoding="utf-8"))
    return rules, catalog(rules, tracked())


def guide(rules, rows):
    src = source_files(rows)
    policy = rules["agentMap"]
    lines = ["# Kyna agent map", "", "Generated from tracked paths and [rules.json](../rules.json).",
             "Run from the workspace root with Python 3.11 or newer.", "", "```sh",
             'python3 -B tests/tooling/agent_map.py "unicode scalar range"',
             "python3 -B tests/tooling/agent_map.py --references text_range",
             "python3 -B tests/tooling/agent_map.py --owner kyna-compiler --json",
             "python3 -B tests/tooling/agent_map.py --file crates/kyna-runtime/src/text/index.rs",
             "```", "", "Search returns candidate locations. Confirm actual callers in source.",
             "A dash means no standalone contract is registered for that file. Package tests may still apply.",
             "See [the architecture guide](architecture.md) for the replacement procedure.", "",
             "## Repository areas", "", "| Area | Paths | Responsibility | Check |",
             "|---|---|---|---|"]
    for name, area in policy["areas"].items():
        paths = ", ".join(area["paths"])
        lines.append(f"| {name} | {paths} | {area['role']} | {area['check']} |")
    for owner, role in policy["owners"].items():
        lines += ["", f"## {owner}", "", role, "",
                  "Retest " + " → ".join(impacted(rules, owner)), "",
                  f"`python3 -B tests/tooling/verify_isolation.py --owner {owner}`", "",
                  "| Source | Standalone test | Immediate caller |", "|---|---|---|"]
        for path in src:
            row = rows[path]
            if row["owner"] != owner:
                continue
            label = path.split("/src/")[1]
            detail = "— | —"
            if "unit" in row:
                detail = f"[{row['unit']}](../{row['test']}) | [{Path(row['parent']).name}](../{row['parent']})"
            lines.append(f"| [{label}](../{path}) | {detail} |")
    return "\n".join(lines) + "\n"
