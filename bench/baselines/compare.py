#!/usr/bin/env python3
"""Compare Criterion results with the committed baseline (Issue 5 §3.1).

Criterion writes `<criterion>/<group>/<bench>/new/estimates.json`. This script
reads the mean point estimate of every benchmark, compares it with
`bench/baselines/criterion.json` and fails when a benchmark is more than
`--threshold` (default 20 %) slower. `--save` writes the current numbers as the
new baseline (run on the reference Mac, M1 Pro 16 GB).

Usage:
    python3 bench/baselines/compare.py                     # check
    python3 bench/baselines/compare.py --save              # update baseline
    python3 bench/baselines/compare.py --criterion target/criterion --json out.json
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
DEFAULT_BASELINE = HERE / "criterion.json"


def criterion_dir(explicit: str | None) -> pathlib.Path:
    if explicit:
        return pathlib.Path(explicit)
    target = os.environ.get("CARGO_TARGET_DIR") or "target"
    return pathlib.Path(target) / "criterion"


def collect(root: pathlib.Path) -> dict[str, float]:
    """benchmark path → mean nanoseconds (Criterion's `new` run)."""
    out: dict[str, float] = {}
    if not root.is_dir():
        return out
    for path in root.rglob("new/estimates.json"):
        key = str(path.parent.parent.relative_to(root)).replace(os.sep, "/")
        try:
            data = json.loads(path.read_text())
            out[key] = float(data["mean"]["point_estimate"])
        except (OSError, KeyError, ValueError) as e:  # pragma: no cover - corrupt run
            print(f"warning: skip {path}: {e}", file=sys.stderr)
    return out


def human(ns: float) -> str:
    if ns >= 1e9:
        return f"{ns / 1e9:.2f} s"
    if ns >= 1e6:
        return f"{ns / 1e6:.2f} ms"
    if ns >= 1e3:
        return f"{ns / 1e3:.1f} µs"
    return f"{ns:.0f} ns"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--criterion", help="Criterion output dir (default $CARGO_TARGET_DIR/criterion)")
    ap.add_argument("--baseline", default=str(DEFAULT_BASELINE))
    ap.add_argument("--threshold", type=float, default=0.20, help="fail above this slowdown (0.20 = 20 %)")
    ap.add_argument("--save", action="store_true", help="write the current numbers as the baseline")
    ap.add_argument("--json", help="also write the raw current numbers here")
    args = ap.parse_args()

    current = collect(criterion_dir(args.criterion))
    if not current:
        print(f"error: no Criterion results in {criterion_dir(args.criterion)}", file=sys.stderr)
        return 2

    if args.json:
        pathlib.Path(args.json).write_text(json.dumps(current, indent=2, sort_keys=True) + "\n")

    if args.save:
        DEFAULT_BASELINE.write_text(json.dumps(current, indent=2, sort_keys=True) + "\n")
        print(f"saved {len(current)} benchmarks → {DEFAULT_BASELINE}")
        return 0

    baseline_path = pathlib.Path(args.baseline)
    if not baseline_path.is_file():
        print(f"error: baseline {baseline_path} missing (run --save on the reference Mac)", file=sys.stderr)
        return 2
    baseline: dict[str, float] = json.loads(baseline_path.read_text())

    regressed: list[tuple[str, float, float]] = []
    missing: list[str] = []
    for key in sorted(current):
        base = baseline.get(key)
        if base is None:
            missing.append(key)
            continue
        ratio = current[key] / base if base > 0 else 1.0
        if ratio > 1.0 + args.threshold:
            regressed.append((key, base, current[key]))
        flag = "REGRESSION" if ratio > 1.0 + args.threshold else ""
        print(f"{ratio:6.2f}x  {human(base):>10} → {human(current[key]):>10}  {key}  {flag}")

    if missing:
        print(f"\n{len(missing)} new benchmark(s) without a baseline (ok, run --save): {', '.join(missing)}")

    if regressed:
        print(f"\n{len(regressed)} benchmark(s) more than {args.threshold:.0%} slower than the baseline:", file=sys.stderr)
        for key, base, cur in regressed:
            print(f"  {key}: {human(base)} → {human(cur)}", file=sys.stderr)
        return 1
    print(f"\nOK: {len(current)} benchmarks, none more than {args.threshold:.0%} slower.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
