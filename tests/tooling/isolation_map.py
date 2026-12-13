"""Keep the offline T3 map and its impact plans synchronized with the checker."""
import json
import math
import statistics
from pathlib import Path

from isolation_graph import impacted
from verify_units import fingerprints

ROOT = Path(__file__).resolve().parents[2]
PAGE = ROOT / "docs/isolation.html"
START = '<script type="application/json" id="contract">'


def measured_times(name, cases):
    if not isinstance(cases, dict) or not cases:
        raise ValueError(f"Missing benchmark cases for {name}")
    result = {}
    for label, case in cases.items():
        if not isinstance(case, dict):
            raise ValueError(f"Invalid benchmark case {name}/{label}")
        samples = case.get("samplesNs")
        count = case.get("iterations")
        if (type(count) is not int or count <= 0 or not isinstance(samples, list)
                or len(samples) != 9
                or any(type(n) not in (int, float) or not math.isfinite(n) or n <= 0 for n in samples)):
            raise ValueError(f"Invalid benchmark samples for {name}/{label}")
        median = statistics.median(samples)
        if type(case.get("medianNs")) not in (int, float) or case["medianNs"] != median:
            raise ValueError(f"Incorrect benchmark median for {name}/{label}")
        result[label] = round(median, 2)
    return result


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
    times = {name: measured_times(name, row.get("cases"))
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
