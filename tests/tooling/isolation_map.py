"""Keep the offline T3 map and its impact plans synchronized with the checker."""
import json
from pathlib import Path

from isolation_graph import impacted
from verify_units import fingerprints

ROOT = Path(__file__).resolve().parents[2]
PAGE = ROOT / "docs/isolation.html"
START = '<script type="application/json" id="contract">'


def contract(rules):
    keys = ("workspaceDependencies", "optionalHosts", "packagingInputs", "isolatedUnits")
    data = json.loads((ROOT / "docs/performance/units.json").read_text())
    if set(data["units"]) != set(rules["isolatedUnits"]):
        raise ValueError("Benchmark every registered unit")
    for name, spec in rules["isolatedUnits"].items():
        src = ROOT / "crates" / spec["owner"] / spec["source"]
        for key, value in fingerprints(name, src).items():
            if data["units"][name].get(key) != value:
                raise ValueError(f"Refresh benchmark for {name} and regenerate the map")
    times = {name: {label: round(case["medianNs"], 2) for label, case in row["cases"].items()}
             for name, row in data["units"].items()}
    return {"machine": data["system"] + " " + data["arch"], "times": times, **{k: rules[k] for k in keys},
            "plans": {k: impacted(rules, k) for k in rules["workspaceDependencies"]}}


def parts():
    prefix, start, rest = PAGE.read_text().partition(START)
    value, end, suffix = rest.partition("</script>")
    if not start or not end:
        raise ValueError("Missing isolation map data")
    return prefix + start, value, end + suffix


def check_map(rules):
    _, data, _ = parts()
    if json.loads(data) != contract(rules):
        raise ValueError("Stale isolation map. Run python3 tests/tooling/isolation_map.py")


if __name__ == "__main__":
    prefix, _, suffix = parts()
    snapshot = json.dumps(contract(json.loads((ROOT / "rules.json").read_text())), indent=2)
    PAGE.write_text(prefix + snapshot.replace("<", "\\u003c") + suffix)
