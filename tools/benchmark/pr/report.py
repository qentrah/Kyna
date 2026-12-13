"""Summarize validated samples. Timing and memory are always lower-is-better."""
import argparse
import json
from pathlib import Path
from metrics import display, summarize


def markdown(data, rows):
    lines = ["# Pull request benchmark comparison", "",
             f"Base `{data['base'][:12]}` and candidate `{data['head'][:12]}` on {data['platform']}.",
             "", "Negative changes mean less time or memory. The review band is ±10%. "
             "Changes outside the band with overlapping sample ranges need a repeat. "
             "A regression requires every candidate sample to exceed every base sample.",
             "", "![Changes by group](groups.png)", "", "![Largest changes](changes.png)",
             "", "[Raw samples](results.json)", "",
             "| Group | Workload | Samples per build | Base median | PR median | Change | Finding |",
             "|---|---|---:|---:|---:|---:|---|"]
    for r in rows:
        old, new = (display(r[k], r["unit"]) for k in ("old", "new"))
        lines.append(f"| {r['group']} | {r['name']} | {r['n']} | {old} | {new} | "
                     f"{r['delta']:+.1f}% | {r['status']} |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--gate", action="store_true")
    args = parser.parse_args()
    data = json.loads((args.directory / "results.json").read_text())
    rows = summarize(data["samples"])
    from charts import render
    render(args.directory, data, rows)
    (args.directory / "README.md").write_text(markdown(data, rows))
    flagged = [row for row in rows if row["status"] == "regression"]
    print(f"{len(rows)} metrics, {len(flagged)} regressions")
    for row in flagged:
        print(f"{row['group']}/{row['name']} {row['delta']:+.1f}%")
    if args.gate and flagged:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
