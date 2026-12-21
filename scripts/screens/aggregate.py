#!/usr/bin/env python3
"""Merge per-screen results into `.context/screens/05/report.{json,html}`.

Reads `tmp/results.jsonl` written by `scripts/screens.sh`; one JSON object per
screen (a screen-diff DiffReport plus title/screen/error/a11y fields).
"""
import argparse
import datetime as dt
import html
import json
import pathlib
import sys


def load_rows(path: pathlib.Path) -> list[dict]:
    rows = []
    if not path.exists():
        return rows
    for line in path.read_text().splitlines():
        line = line.strip()
        if line:
            rows.append(json.loads(line))
    return rows


def pending_codes(path: pathlib.Path) -> list[str]:
    codes = []
    if path.exists():
        for line in path.read_text().splitlines():
            if line.strip() and not line.startswith("#"):
                codes.append(line.split("\t")[0])
    return codes


def build(rows: list[dict], pending: list[str]) -> dict:
    screens = []
    for row in sorted(rows, key=lambda r: r.get("code", "")):
        screens.append(
            {
                "code": row.get("code"),
                "screen": row.get("screen"),
                "title": row.get("title"),
                "score": round(float(row["dssim"]), 5) if "dssim" in row else None,
                "ssim": round(float(row["ssim"]), 5) if "ssim" in row else None,
                "threshold": row.get("threshold"),
                "pass": bool(row.get("pass", False)),
                "changed_fraction": row.get("changed_fraction"),
                "mean_abs_error": row.get("mean_abs_error"),
                "exception": row.get("exception"),
                "error": row.get("error"),
                "actual": f"actual/{row['code']}.png",
                "reference": f"paper/{row['code']}.png",
                "heatmap": f"diff/{row['code']}.png" if row.get("heatmap") else None,
                "a11y": row.get("a11y"),
            }
        )
    a11y_rows = [s for s in screens if s.get("a11y")]
    totals = {
        "total": sum(s["a11y"]["total"] for s in a11y_rows),
        "critical": sum(s["a11y"].get("critical", 0) for s in a11y_rows),
        "serious": sum(s["a11y"].get("serious", 0) for s in a11y_rows),
        "moderate": sum(s["a11y"].get("moderate", 0) for s in a11y_rows),
        "minor": sum(s["a11y"].get("minor", 0) for s in a11y_rows),
        "ax_nodes": sum(s["a11y"].get("ax_nodes", 0) for s in a11y_rows),
    }
    return {
        "generated": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "summary": {
            "screens": len(screens),
            "pass": sum(1 for s in screens if s["pass"]),
            "fail": sum(1 for s in screens if not s["pass"] and not s.get("error")),
            "errors": sum(1 for s in screens if s.get("error")),
            "exceptions": sum(1 for s in screens if s.get("exception")),
            "target": 0.02,
            "a11y": (
                {
                    "screens": len(a11y_rows),
                    "screens_with_violations": sum(1 for s in a11y_rows if s["a11y"]["total"]),
                    **totals,
                }
                if a11y_rows
                else None
            ),
        },
        "pending": pending,
        "screens": screens,
    }


def img(src: str | None, alt: str) -> str:
    if not src:
        return '<div class="missing">–</div>'
    return f'<a href="{html.escape(src)}"><img src="{html.escape(src)}" alt="{html.escape(alt)}" loading="lazy"></a>'


def render(report: dict) -> str:
    s = report["summary"]
    a11y = s.get("a11y")
    if a11y:
        a11y_text = (
            f"{a11y['screens']} screens · {a11y['total']} violations "
            f"({a11y['critical']} critical, {a11y['serious']} serious, "
            f"{a11y['moderate']} moderate, {a11y['minor']} minor)"
        )
    else:
        a11y_text = "not run (add --a11y)"

    rows = []
    for screen in report["screens"]:
        score = "–" if screen["score"] is None else f"{screen['score']:.4f}"
        state = "pass" if screen["pass"] else "fail"
        if screen.get("error"):
            state = "error"
        extra = []
        if screen.get("exception"):
            extra.append(f"exception: {html.escape(screen['exception'])}")
        if screen.get("error"):
            extra.append(html.escape(screen["error"]))
        if screen.get("a11y"):
            a = screen["a11y"]
            extra.append(f"axe {a['total']} ({a.get('critical', 0)} critical, {a.get('serious', 0)} serious)")
        rows.append(
            f"""
    <tr class="{state}">
      <td class="code">{html.escape(str(screen['code']))}<br><span class="title">{html.escape(screen.get('title') or '')}</span></td>
      <td>{img(screen['actual'], 'actual ' + str(screen['code']))}</td>
      <td>{img(screen['reference'], 'paper ' + str(screen['code']))}</td>
      <td>{img(screen['heatmap'], 'diff ' + str(screen['code']))}</td>
      <td class="score"><span class="badge">{html.escape(state)}</span><br>{score}<br><span class="thr">≤ {screen.get('threshold') or 0.02}</span>
        <div class="extra">{'<br>'.join(extra)}</div></td>
    </tr>"""
        )

    return f"""<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Paper Writer — design harness</title>
<style>
  :root {{ color-scheme: light dark; font: 13px/1.45 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }}
  body {{ margin: 24px; background: #f6f6f8; color: #1d1d1f; }}
  @media (prefers-color-scheme: dark) {{ body {{ background: #1c1c1e; color: #f2f2f7; }} table {{ background: #2c2c2e !important; }} th {{ background: #3a3a3c !important; }} }}
  h1 {{ font-size: 20px; margin: 0 0 4px; }}
  .meta {{ color: #6e6e73; margin-bottom: 18px; }}
  .cards {{ display: flex; gap: 12px; flex-wrap: wrap; margin-bottom: 20px; }}
  .card {{ background: #fff; border-radius: 10px; padding: 10px 14px; box-shadow: 0 1px 2px #0001; min-width: 130px; }}
  .card b {{ display: block; font-size: 20px; }}
  table {{ width: 100%; border-collapse: collapse; background: #fff; border-radius: 10px; overflow: hidden; box-shadow: 0 1px 2px #0001; }}
  th, td {{ padding: 8px; text-align: left; vertical-align: top; border-bottom: 1px solid #0001; }}
  th {{ background: #ededf0; font-weight: 600; font-size: 12px; position: sticky; top: 0; }}
  td img {{ width: 260px; max-height: 170px; object-fit: contain; object-position: top left; background: #fff; border-radius: 4px; }}
  .code {{ font: 600 12px ui-monospace, monospace; white-space: nowrap; }}
  .title {{ font: 400 11px -apple-system, sans-serif; color: #6e6e73; }}
  .score {{ white-space: nowrap; text-align: right; }}
  .thr, .extra {{ color: #6e6e73; font-size: 11px; }}
  .badge {{ display: inline-block; padding: 1px 7px; border-radius: 99px; color: #fff; font-size: 11px; }}
  tr.pass .badge {{ background: #2f7d32; }}
  tr.fail .badge {{ background: #b3261e; }}
  tr.error .badge {{ background: #8a6d00; }}
  tr.fail td, tr.error td {{ background: #ff00000a; }}
  .missing {{ color: #8a8a8e; padding: 20px; }}
  .pending {{ color: #6e6e73; font-size: 12px; margin-top: 16px; }}
</style>
<h1>Paper Writer — design harness</h1>
<div class="meta">Generated {html.escape(report['generated'])} · DSSIM = 1/SSIM − 1 · target ≤ {report['summary']['target']} · snapshots 1520×930 CSS px, references are the Paper “Window” frame</div>
<div class="cards">
  <div class="card"><b>{s['pass']}/{s['screens']}</b>pass</div>
  <div class="card"><b>{s['fail']}</b>over target</div>
  <div class="card"><b>{s['errors']}</b>missing input</div>
  <div class="card"><b>{s['exceptions']}</b>documented exception</div>
  <div class="card" style="min-width:320px"><b>a11y</b>{html.escape(a11y_text)}</div>
</div>
<table>
  <thead><tr><th>Screen</th><th>Actual (app)</th><th>Reference (Paper)</th><th>Heatmap</th><th>Score</th></tr></thead>
  <tbody>{''.join(rows)}</tbody>
</table>
<div class="pending"><b>Pending deep links:</b> {html.escape(', '.join(report['pending'])) or 'none'}</div>
</html>
"""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dir", default=".context/screens/05")
    parser.add_argument("--pending", default="scripts/screens/pending.txt")
    args = parser.parse_args()
    out = pathlib.Path(args.dir)
    rows = load_rows(out / "tmp" / "results.jsonl")
    report = build(rows, pending_codes(pathlib.Path(args.pending)))
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    (out / "report.html").write_text(render(report))
    if not report["screens"]:
        print("aggregate: no results", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
