"""Render the JSON comparison as a self-contained visual report."""
import json
import statistics
import sys
from pathlib import Path

data = json.loads(Path(sys.argv[1]).read_text())
runs = data["runs"]
names = sorted({row["language"] for row in runs})
parts = ['''<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>HTTP proxy comparison</title><style>
body{font:15px/1.4 var(--font-sans,system-ui);color:var(--foreground,inherit);margin:0}
h2{font-size:18px;margin:14px 0 2px}p{margin:2px 0 12px}
section{padding:10px 0;border-top:1px solid var(--border,#aaa)}
strong{display:block;margin-bottom:6px}
.row{display:grid;grid-template-columns:130px 1fr;align-items:center;gap:8px;margin:3px 0}
.track{height:10px;background:var(--secondary,#eee);border-radius:3px}
.bar{height:100%;border-radius:3px}
.Kyna{background:var(--chart-1,#287879)}.Baseline,.Rust{background:var(--chart-2,#936490)}.Go{background:var(--chart-3,#ad7844)}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:12px}
</style><h2>HTTP forwarding on loopback</h2>
<p>Median across repeated runs. Each group uses its own scale.</p>''']
for clients, path in sorted({(r.get("clients", 1), r.get("path", "/plain") == "/plain") for r in runs}):
    group = [r for r in runs if r.get("clients", 1) == clients and (r.get("path", "/plain") == "/plain") == path]
    parts.append(f'<h2>{"Forwarded" if path else "Local"} · clients {clients}</h2>')
    for size, label in [(2, "Tiny reply"), (131072, "Large reply")]:
        parts.append(f'<section><h2>{label}</h2><div class="grid">')
        for key, title, direction in [
            ("rps", "Throughput", "Longer is faster"),
            ("p95_ms", "Tail latency", "Shorter is faster"),
            ("process_cpu_ms", "Server CPU time", "Shorter uses less CPU"),
        ]:
            values = {name: statistics.median(r[key] for r in group
                      if r["size"] == size and r["language"] == name) for name in names}
            parts.append(f"<div><strong>{title}</strong><p>{direction}</p>")
            for name, value in values.items():
                width = 100 * value / max(values.values())
                parts.append(f'<div class="row"><span>{name} {value:.3f}</span><div class="track">'
                             f'<div class="bar {name}" style="width:{width:.2f}%"></div></div></div>')
            parts.append("</div>")
        parts.append("</div></section>")
Path(sys.argv[2]).write_text("".join(parts) + "</html>")
