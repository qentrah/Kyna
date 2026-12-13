"""Check explicit dynamic types in shipped templates with the Kyna lexer."""
import json
from pathlib import Path
import subprocess
import sys
from typing import TypedDict

ROOT = Path(__file__).resolve().parents[2]


class Token(TypedDict):
    kind: str
    lexeme: str
    line: int
    column: int


def tokens(cli: Path, source: str) -> list[Token]:
    output = subprocess.check_output([cli, "tokens", "-", "--json"], input=source,
                                     encoding="utf-8", timeout=30)
    return json.loads(output)["tokens"]


def check(cli: Path, path: str, source: str, exception: dict[str, str] | None) -> None:
    items = tokens(cli, source)
    dynamic = {i for i, token in enumerate(items) if token["kind"] == "any type"}
    if exception is not None:
        signature = exception["signature"]
        parts = tokens(cli, signature + " {")
        if (not exception["reason"].strip() or not signature.startswith("export ")
                or "{" in signature or not any(t["kind"] == "any type" for t in parts)):
            raise ValueError(f"{path}: invalid dynamic signature exception")
        pattern = [(t["kind"], t["lexeme"]) for t in parts if t["lexeme"]]
        actual = [(t["kind"], t["lexeme"]) for t in items]
        matches = [i for i in range(len(actual)) if actual[i:i + len(pattern)] == pattern]
        if len(matches) != 1:
            raise ValueError(f"{path}: stale or ambiguous dynamic signature exception")
        dynamic.difference_update(range(matches[0], matches[0] + len(pattern)))
    if dynamic:
        t = items[min(dynamic)]
        raise ValueError(f"{path}:{t['line']}:{t['column']}: replace any with a concrete type")


def main(cli: Path) -> None:
    rules = json.loads((ROOT / "rules.json").read_text(encoding="utf-8"))
    exceptions = rules["codeQuality"]["templateAnyExceptions"]
    paths = subprocess.check_output(["git", "ls-files", "-z", "--", "templates/"],
                                    cwd=ROOT, encoding="utf-8").split("\0")
    files = [p for p in paths if p.endswith((".ky", ".kyna"))]
    if not files or set(exceptions) - set(files):
        raise ValueError("Missing templates or obsolete template exception paths")
    for path in files:
        check(cli, path, (ROOT / path).read_text(encoding="utf-8"), exceptions.get(path))
    print(f"Verified {len(files)} templates and {len(exceptions)} dynamic signatures")


if __name__ == "__main__":
    try:
        main(Path(sys.argv[1]).resolve())
    except ValueError as error:
        raise SystemExit(str(error)) from error
