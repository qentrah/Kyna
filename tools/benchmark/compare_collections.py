#!/usr/bin/env python3
"""Check FIFO order, string deduplication and ordinary array operations."""
from paired_native import compare


def program(doc):
    source = ['var t = 0;', 'var result = 0;', 'const q = createQueue();']
    expected = {}

    def batch(name, count, body, check=1):
        expected[name] = (count, check)
        source.append(f'''result = 0;
t = timeNow();
loop (var i = 0; i < {count}; i = i + 1) {{ {body} }}
print("{name}", timeNow() - t, result);''')

    def fill(size):
        source.append(f'loop (var i = 0; i < {size}; i = i + 1) {{ enqueue(q, i); }}')

    take = 'if (dequeue(q) == i) { result = result + 1; }'
    for size in (1024, 4096, 8192):
        fill(size)
        batch(f"drain_{size}", size, take)
    for size in (4, 1024):
        fill(size)
        batch(f"rotate_{size}", 20000, take + f' enqueue(q, i + {size});')
        source.append('q.clear();')

    fill(4096)
    batch("index", 100000, 'if (q[i % 4096] == i % 4096) { result = result + 1; }')
    batch("stack", 100000, 'push(q, i); if (pop(q) == i) { result = result + 1; }')
    batch("slice", 500, 'result = result + len(q.slice(200, 2200));', 2000)
    batch("int_unique", 30, 'result = result + len(unique(q));', 4096)
    source.append('q.clear(); loop (var i = 0; i < 4096; i = i + 1) { push(q, i % 4); }')
    batch("int_four", 40, 'result = result + len(unique(q));', 4)
    source.append('const doc = readFile("README.md");')
    batch("split_lines", 500, 'result = result + len(textSplit(doc, "\\n"));',
          len(doc.split("\n")))
    source.append('const lines = textSplit(doc, "\\n");')
    batch("readme_lines", 200, 'result = result + len(unique(lines));',
          len(set(doc.split("\n"))))
    source.append('const previews = [];')
    batch("line_pipeline", 200, """q.clear();
    previews.clear();
    loop (var j = 0; j < len(lines); j = j + 1) { enqueue(q, lines[j]); }
    loop (var j = 0; j < len(lines); j = j + 1) {
        const line: str = dequeue(q);
        push(previews, textLower(textTrim(line)));
    }
    result = result + len(unique(previews));""",
          len({s.strip().lower() for s in doc.split("\n")}))
    for size, keys, repeat in [(16, 16, 5000), (4096, 1, 100), (4096, 4, 100),
                               (4096, 8, 30), (4096, 128, 4), (1024, 1024, 2), (4096, 4096, 1),
                               (8192, 8192, 1)]:
        source.append(f'''q.clear();
loop (var i = 0; i < {size}; i = i + 1) {{
    push(q, "item-" + toString(i % {keys}));
}}''')
        batch(f"ids_{size}_{keys}", repeat, 'result = result + len(unique(q));', keys)
    return "\n".join(source) + "\n", expected


if __name__ == "__main__":
    compare(program, __doc__)
