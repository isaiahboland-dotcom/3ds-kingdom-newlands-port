#!/usr/bin/env python3
"""Summarise and compare benchmark CSVs from the 3DS `benchmark` build.

    python3 -I tools/bench_compare.py run-001.csv
    python3 -I tools/bench_compare.py A.csv B.csv [--threshold 5]

One file: prints the frame-time summary (frames, average FPS, min / avg /
p50 / p95 / p99 / max frame ms, share of frames over 16.7 and 33.3 ms) and
the average of each phase column. Two files: the same for both, then the
change from A (baseline) to B in avg / p95 / p99 frame time and avg FPS.
It exits 1 when B is slower than A by more than the threshold percent
(default 5) in avg, p95 or p99, so it can gate a script.

Statistics follow `scene::bench`: nearest-rank percentiles over `frame_ms`.
Lines starting with `#` (run metadata) are skipped. Standard library only.
"""

import argparse
import csv
import math
import sys

BUDGETS = (1000.0 / 60.0, 1000.0 / 30.0)
PHASES = ("sim_ms", "sound_ms", "wait_ms", "scene_ms", "submit_ms", "gpu_ms")
GATES = ("avg_ms", "p95_ms", "p99_ms")


def read_run(path):
    """Returns (metadata lines, list of row dicts of floats) of a run CSV."""
    meta, lines = [], []
    with open(path, newline="", encoding="utf-8") as f:
        for line in f:
            if line.startswith("#"):
                meta.append(line[1:].strip())
            elif line.strip():
                lines.append(line)
    rows = []
    for r in csv.DictReader(lines):
        rows.append({k: float(v) for k, v in r.items() if v not in (None, "")})
    if not rows or "frame_ms" not in rows[0]:
        raise ValueError(f"{path}: no frame_ms rows")
    return meta, rows


def percentile(sorted_ms, p):
    """Nearest rank, as `scene::bench::percentile`."""
    rank = min(max(math.ceil(p * len(sorted_ms)), 1), len(sorted_ms))
    return sorted_ms[rank - 1]


def summarize(rows):
    ms = [r["frame_ms"] for r in rows]
    s = sorted(ms)
    n = len(ms)
    total = sum(ms)
    out = {
        "frames": n,
        "total_ms": total,
        "avg_ms": total / n,
        "min_ms": s[0],
        "p50_ms": percentile(s, 0.50),
        "p95_ms": percentile(s, 0.95),
        "p99_ms": percentile(s, 0.99),
        "max_ms": s[-1],
        "over_16_7_pct": 100.0 * sum(m > BUDGETS[0] for m in ms) / n,
        "over_33_3_pct": 100.0 * sum(m > BUDGETS[1] for m in ms) / n,
        "avg_fps": n * 1000.0 / total if total else 0.0,
    }
    for p in PHASES:
        if p in rows[0]:
            out[p] = sum(r[p] for r in rows) / n
    return out


def show(name, meta, s):
    print(f"== {name}")
    for m in meta:
        print(f"   {m}")
    print(
        f"   frames {s['frames']}  run {s['total_ms'] / 1000:.1f} s  "
        f"avg FPS {s['avg_fps']:.2f}"
    )
    print(
        "   frame ms: min {min_ms:.2f}  avg {avg_ms:.2f}  p50 {p50_ms:.2f}  "
        "p95 {p95_ms:.2f}  p99 {p99_ms:.2f}  max {max_ms:.2f}".format(**s)
    )
    print(
        "   over 16.7 ms: {over_16_7_pct:.1f}%   over 33.3 ms: "
        "{over_33_3_pct:.1f}%".format(**s)
    )
    phases = [f"{p[:-3]} {s[p]:.2f}" for p in PHASES if p in s]
    if phases:
        print("   avg phase ms: " + "  ".join(phases))


def compare(a, b, threshold):
    """Prints the A -> B table; returns the metrics that regressed."""
    print(f"== change A -> B (regression threshold {threshold:g}%)")
    print(f"   {'metric':<10}{'A':>10}{'B':>10}{'delta':>10}{'%':>9}")
    bad = []
    for key in ("avg_ms", "p50_ms", "p95_ms", "p99_ms", "max_ms", "avg_fps"):
        va, vb = a[key], b[key]
        pct = 100.0 * (vb - va) / va if va else 0.0
        # Higher frame time is worse; higher FPS is better.
        worse = pct > threshold if key != "avg_fps" else False
        flag = ""
        if key in GATES and worse:
            bad.append(key)
            flag = "  REGRESSION"
        print(f"   {key:<10}{va:>10.2f}{vb:>10.2f}{vb - va:>+10.2f}{pct:>+8.1f}%{flag}")
    return bad


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("a", help="run CSV (the baseline when two are given)")
    ap.add_argument("b", nargs="?", help="second run CSV, compared with the first")
    ap.add_argument(
        "--threshold",
        type=float,
        default=5.0,
        help="percent slower than A that counts as a regression (default 5)",
    )
    args = ap.parse_args(argv)
    try:
        meta_a, rows_a = read_run(args.a)
        sa = summarize(rows_a)
        show("A" if args.b else "run", meta_a, sa)
        if not args.b:
            return 0
        meta_b, rows_b = read_run(args.b)
        sb = summarize(rows_b)
    except (OSError, ValueError, KeyError) as e:
        print(f"bench_compare: {e}", file=sys.stderr)
        return 2
    show("B", meta_b, sb)
    bad = compare(sa, sb, args.threshold)
    if bad:
        print(f"REGRESSION: {', '.join(bad)} slower by more than {args.threshold:g}%")
        return 1
    print("no regression over the threshold")
    return 0


if __name__ == "__main__":
    sys.exit(main())
