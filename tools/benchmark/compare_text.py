#!/usr/bin/env python3
"""Build and compare the same checked text operations with two Kyna CLIs."""
import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def program(doc):
    # Each case supplies the expression, batch size and expected scalar count.
    cases = {
        "preview": ("textSlice(doc, 0, 80)", 10000, 80),
        "preview16": ("textSlice(book, 0, 80)", 10000, 80),
        "preview64": ("textSlice(large, 0, 80)", 10000, 80),
        "suffix": ("textSlice(doc, -24)", 3000, 24),
        "word": ("textSlice(doc, 4800, 4808)", 2000, 8),
        "word_back": ("textSlice(doc, -4800, -4792)", 2000, 8),
        "header": ("textLower(header)", 100000, 32),
        "trim": ("textTrim(header)", 100000, 32),
        "greeting": ("textUpper(textTrim(greeting))", 50000, 8),
        "trim_spaces": ("textTrim(greeting)", 100000, 8),
        "paragraph": ("textUpper(doc)", 100, len(doc)),
        "full_slice": ("textSlice(doc, 0)", 2000, len(doc)),
        "tiny": ('textSlice("Kyna", 1, 4)', 100000, 3),
        "mixed": ("textSlice(msg, -7, -1)", 10000, 6),
        "unicode_front": ("textSlice(multi, 0, 8)", 5000, 8),
        "unicode_end": ("textSlice(multi, -9, -1)", 5000, 8),
        "unicode_middle": ("textSlice(multi, -4096, -4095)", 2000, 1),
        "unicode_far": ("textSlice(multi, -8000, -7992)", 2000, 8),
    }
    source = r'''const doc = readFile("README.md");
var book = doc;
var multi = "字éأ🌎";
loop (var i = 0; i < 4; i = i + 1) { book = book + book; }
const large = book + book + book + book;
loop (var i = 0; i < 11; i = i + 1) { multi = multi + multi; }
const header = "Access-Control-Allow-Credentials";
const greeting = "  Héllo 世界  ";
const msg = "أهلا 🌎" + doc + "世界😊 é ";
var result = 0;
var t = timeNow();
loop (var i = 0; i < 200; i = i + 1) {
    const lines = textSplit(doc, "\n");
    loop (var j = 0; j < len(lines); j = j + 1) {
        const line = textLower(textTrim(lines[j]));
        if (textContains(line, "kyna")) { result = result + 1; }
    }
}
print("search", timeNow() - t, result);
'''
    expected = {"search": (200, sum("kyna" in s.strip().lower() for s in doc.split("\n")))}
    for name, (expr, count, length) in cases.items():
        expected[name] = (count, length)
        source += f'''result = 0;
t = timeNow();
loop (var i = 0; i < {count}; i = i + 1) {{ result = result + len({expr}); }}
print("{name}", timeNow() - t, result);
'''
    return source, expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=16)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("at least two rounds are required")
    doc = (ROOT / "README.md").read_bytes()
    source, expected = program(doc.decode("utf-8"))
    samples = {k: {"before": [], "after": []} for k in expected}
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path / "README.md").write_bytes(doc)
        (path / "text.ky").write_text(source, encoding="utf-8")
        versions = {"before": args.before.resolve(), "after": args.after.resolve()}
        for version, ky in versions.items():
            subprocess.run([ky, "build", "text.ky", "-o", version], cwd=path, check=True)
        for i in range(-1, args.rounds):
            for version in (reversed(versions) if i % 2 else versions):
                lines = subprocess.check_output([path / version], cwd=path, text=True).splitlines()
                if [line.split()[0] for line in lines] != list(expected):
                    raise ValueError(f"unexpected output from {version}")
                for line in lines:
                    key, elapsed, checksum = line.split()
                    count, result = expected[key]
                    if int(checksum) != count * result:
                        raise ValueError(f"{version} returned {line}, expected {count * result}")
                    if i >= 0:
                        samples[key][version].append(int(elapsed) / count)
    for name, pair in samples.items():
        old, new = map(statistics.median, pair.values())
        print(f"{name:18} {old:10.2f} -> {new:10.2f} ns  {old/new:.2f}x")
    report = {
        "platform": platform.platform(),
        "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
        "readme_sha256": hashlib.sha256(doc).hexdigest(),
        "program_sha256": hashlib.sha256(source.encode()).hexdigest(),
        "cli_sha256": {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in versions.items()},
        "rounds": args.rounds,
        "warmups": 1,
        "iterations_and_expected_result": expected,
        "samples_ns": samples,
    }
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
