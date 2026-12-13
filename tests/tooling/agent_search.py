"""Sparse TF-IDF over code sections. No network, learned model or persistent index."""
from collections import Counter
import math
from pathlib import Path
import re

from agent_catalog import ROOT

DEFINITION = re.compile(
    r"^\s*(?:(?:pub(?:\([^)]*\))?|export|async|unsafe|const|open|default|public|static)\s+)*"
    r"(?:fn|func|function|def|class|struct|enum|trait|mod|intf|interface|type|macro_rules!)\s+([\w$]+)"
)
CODE = {".rs", ".ky", ".kyna", ".js", ".mjs", ".py", ".go", ".swift", ".sh", ".ps1"}
WORDS = re.compile(r"[^\W_]+")
CAMEL = re.compile(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])")


def tokens(text):
    return [s for s in WORDS.findall(CAMEL.sub(" ", text).casefold()) if len(s) > 1]


def sections(path, root=ROOT):
    source = root / path
    if source.suffix not in CODE or source.is_symlink():
        yield 1, "", ""
        return
    start, symbol, lines = 1, "", []
    with source.open(encoding="utf-8") as stream:
        for n, line in enumerate(stream, 1):
            match = DEFINITION.match(line)
            if match or len(lines) == 64:
                if lines:
                    yield start, symbol, "".join(lines)
                start, lines = n, []
                if match:
                    symbol = match[1]
            lines.append(line)
    yield start, symbol, "".join(lines)


def symbols(path):
    return [{"name": name, "line": line} for line, name, body in sections(path)
            if name and DEFINITION.match(body)]


def weight(count, frequency, size):
    return (1 + math.log(count)) * (1 + math.log((size + 1) / (frequency + 1)))


def search(query, rows, rules, limit=8):
    terms = Counter(tokens(query))
    if not terms:
        raise ValueError("Use at least one search term with two characters")
    documents, frequencies = [], Counter()
    for path, row in rows.items():
        contract = rules["isolatedUnits"].get(row.get("unit"), {}).get("contract", "")
        for line, name, body in sections(path):
            words = Counter(tokens(body[:32768]))
            words.update(tokens(Path(path).stem) * 3 + tokens(path) + tokens(name) * 5)
            words.update(tokens(contract) * 3)
            frequencies.update(words.keys())
            documents.append((row, line, name, words))
    size = len(documents)

    def vector(counts):
        values = {k: weight(v, frequencies[k], size) for k, v in counts.items()}
        norm = math.sqrt(sum(x*x for x in values.values())) or 1
        return {k: v/norm for k, v in values.items()}

    target, matches = vector(terms), []
    for row, line, name, words in documents:
        if words.keys().isdisjoint(terms):
            continue
        values = vector(words)
        score = sum(v * values.get(k, 0) for k, v in target.items())
        matches.append(dict(**row, line=line, symbol=name, score=round(score, 6),
                            exact=bool(name) and tokens(name) == tokens(query),
                            coverage=len(words.keys() & terms.keys())))
    return sorted(matches, key=lambda m: (-m["exact"], -m["coverage"], -m["score"], m["path"], m["line"]))[:limit]


def references(name, rows):
    """Report textual occurrences. These include comments, strings and namesakes."""
    if not name.isidentifier():
        raise ValueError("Supply one identifier for --references")
    pattern = re.compile(r"\b" + re.escape(name) + r"\b")
    found = []
    for path, row in rows.items():
        for start, symbol, body in sections(path):
            for offset, line in enumerate(body.splitlines()):
                if pattern.search(line):
                    found.append(dict(**row, line=start + offset, symbol=symbol))
    return found
