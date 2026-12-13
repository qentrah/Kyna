"""Find files, declarations, test commands and downstream packages in Kyna."""
import argparse
import json
from pathlib import Path

from agent_catalog import GUIDE, check_limits, guide, load
from agent_search import references, search, symbols


def main():
    rules, rows = load()
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="regenerate docs/agent-map.md")
    mode.add_argument("--check", action="store_true", help="verify ownership, limits and guide")
    mode.add_argument("--references", help="find all textual occurrences of an identifier")
    mode.add_argument("--file", help="tracked path relative to repository root")
    mode.add_argument("query", nargs="?", help="rank source sections by cosine similarity")
    parser.add_argument("--owner", choices=sorted({r["owner"] for r in rows.values()}))
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--limit", type=int, default=8, help="maximum search results")
    args = parser.parse_args()
    if args.check or args.write:
        if args.owner:
            parser.error("Architecture checks cover the complete workspace")
        check_limits(rules, rows)
        content = guide(rules, rows)
        if args.write:
            GUIDE.write_text(content, encoding="utf-8")
        if GUIDE.read_text(encoding="utf-8") != content:
            parser.error("Stale guide. Run python3 -B tests/tooling/agent_map.py --write")
        print(f"Mapped {len(rows)} files and {len(rules['isolatedUnits'])} standalone contracts")
        return
    if args.owner:
        rows = {p: r for p, r in rows.items() if r["owner"] == args.owner}
    if args.file:
        path = Path(args.file).as_posix()
        if path not in rows:
            parser.error("Select a tracked file belonging to the selected owner")
        rows = {path: rows[path]}
    if args.references is not None:
        results = references(args.references, rows)
    elif args.query is not None:
        if args.limit < 1:
            parser.error("Use a positive result limit")
        results = search(args.query, rows, rules, args.limit)
    else:
        results = [dict(**row, symbols=symbols(p)) for p, row in rows.items()]
    if args.json:
        print(json.dumps(results, ensure_ascii=False, indent=2))
        return
    for row in results:
        path = row["path"]
        if "line" in row:
            path += f":{row['line']}  {row['symbol']}"
        if "score" in row:
            path += f"  ({row['score']:.3f})"
        print(f"{row['owner']}  {path}")
        if args.file or args.query:
            for s in row.get("symbols", []):
                print(f"  {s['line']}  {s['name']}")
            if "unit" in row:
                print("  Parent:", row["parent"], " Test:", row["test"])
                print(" ", row["focus"])
            if "retest" in row:
                print("  Retest:", " -> ".join(row["retest"]))
            print(" ", row["check"])


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
