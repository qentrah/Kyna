"""Validate paired samples and calculate one verdict per measured metric."""
import math
import statistics


def summarize(samples):
    rows = []
    for key, data in samples.items():
        before, after = data["before"], data["after"]
        if len(before) != len(after) or len(before) < 3:
            raise ValueError(f"incomplete comparison for {key}")
        if not all(math.isfinite(x) and x > 0 for x in before + after):
            raise ValueError(f"invalid sample for {key}")
        old, new = map(statistics.median, (before, after))
        delta = 100 * (new - old) / old
        if delta >= 10:
            status = "regression" if min(after) > max(before) else "review"
        elif delta <= -10:
            status = "improved" if max(after) < min(before) else "review"
        else:
            status = "within band"
        group, name = key.split("/", 1)
        rows.append(dict(group=group, name=name, old=old, new=new, delta=delta,
                         status=status, n=len(before), unit=data["unit"]))
    if not rows:
        raise ValueError("empty benchmark suite")
    return rows


def display(value, unit):
    if unit == "bytes":
        return f"{value / 1048576:.2f} MiB"
    for scale, label in [(1e9, "s"), (1e6, "ms"), (1e3, "µs"), (1, "ns")]:
        if value >= scale or scale == 1:
            return f"{value / scale:.2f} {label}"


def groups(rows):
    for group in dict.fromkeys(row["group"] for row in rows):
        items = [r for r in rows if r["group"] == group]
        ratio = statistics.geometric_mean(r["new"] / r["old"] for r in items)
        yield group, len(items), (ratio - 1) * 100
