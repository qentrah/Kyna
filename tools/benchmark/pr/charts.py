"""Render portable PNGs for GitHub using only the collected comparison rows."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from metrics import display, groups


NAMES = {
    "check RSS": "Check memory", "build + run RSS": "Build + run memory",
    "HTTP": "HTTP mock responses", "proxy": "HTTP loopback",
    "digits": "Neural network", "phases": "Compiler and REPL", "Wasm": "Wasm waves",
}


def font(size, bold=False):
    for filename in ("DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf",
                     "/System/Library/Fonts/Supplemental/Arial" + (" Bold" if bold else "") + ".ttf"):
        try:
            return ImageFont.truetype(filename, size)
        except OSError:
            pass
    return ImageFont.load_default(size=size)


def chart(path, title, caption, rows, revision):
    width, height = 1440, 234 + len(rows) * 54
    image = Image.new("RGB", (width, height), "#191a1b")
    draw = ImageDraw.Draw(image)

    def label(x, y, string, size=24, color="#fafafa", bold=False, anchor="lm"):
        draw.text((x, y), string, font=font(size, bold), fill=color, anchor=anchor)

    muted = "#bbbec2"
    label(48, 48, title, 38, bold=True)
    label(48, 98, caption, 24, muted)
    label(1392, 49, revision, 22, muted, anchor="rm")
    zero = 1010
    scale = 230 / max(10, max(abs(r[-1]) for r in rows))
    label(48, 157, "WORKLOAD", 20, muted, True)
    label(725, 157, "COMPARISON", 20, muted, True, "rm")
    label(zero, 157, "LOWER     |     HIGHER", 20, muted, True, "mm")
    label(1392, 157, "CHANGE", 20, muted, True, "rm")
    for i, (key, values, delta) in enumerate(rows):
        y = 205 + 54 * i
        draw.line((48, y-26, 1392, y-26), "#343638")
        label(48, y, key, 23)
        label(725, y, values, 23, muted, anchor="rm")
        x = zero + round(delta * scale)
        draw.rectangle((min(x, zero), y-9, max(x, zero), y+9),
                       "#fafafa" if delta < 0 else "#93969b")
        draw.line((zero, y-26, zero, y+26), "#64676a")
        change = f"{delta:+.1f}%" if abs(delta) >= 0.05 else "0.0%"
        label(1392, y, change, 25, bold=True, anchor="rm")
    image.save(path)


def render(directory: Path, data, rows):
    revision = data["base"][:8] + "  /  " + data["head"][:8]
    categories = [(NAMES.get(group, group.capitalize()), f"{count} metrics" if count != 1 else "1 metric", delta)
                  for group, count, delta in groups(rows)]
    chart(directory / "groups.png", "Kyna   /   Across the suite",
          "Geometric mean of PR-to-base median ratios by group. Lower means less time or memory.",
          categories, revision)
    ranked = sorted(rows, key=lambda r: r["delta"])
    selected = ranked[:6] + ranked[-6:] if len(rows) > 12 else ranked
    changes = [(NAMES.get(r["group"], r["group"].capitalize()) + " / " + r["name"],
                "  →  ".join(display(r[k], r["unit"]) for k in ("old", "new")), r["delta"])
               for r in selected]
    chart(directory / "changes.png", "Kyna   /   Largest decreases and increases",
          "Base median to PR median. These are individual measurements, including noisy results.",
          changes, revision)
