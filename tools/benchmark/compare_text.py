#!/usr/bin/env python3
"""Build and compare the same checked text operations with two Kyna CLIs."""
from paired_native import compare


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


if __name__ == "__main__":
    compare(program, __doc__)
