# Screen harness data

`scripts/screens.sh` reads this directory (spec §1.1, agent brief).

- `artboards.tsv` — copy of the design agent's list: `code`, `title`, `artboard`,
  `window` node id. Recopy before a final run; never edit by hand.
- `exceptions.toml` — DSSIM target and per-screen masks. Masks are normalized
  rectangles `[x, y, w, h]`; the Paper pixels are copied over the snapshot there.
  Used for the Münster copy screens (overview §1.4): copy differs, layout is compared.
- `pending.txt` — artboards without a deterministic deep link yet. The default
  run skips them; the coverage test allows them.
- `aggregate.py` — merges `tmp/results.jsonl` into `report.json` / `report.html`.

The script builds `screen-diff` + `paper-writer` once and copies them to
`.context/screens/05/bin/`, then runs the copies (a shared `CARGO_TARGET_DIR`
means the build lock and other worktrees' rebuilds would otherwise stall or
swap the engine mid-pass). After Rust changes, run with `--rebuild`.

Code mapping: the design's `11F′` is the app's `11F-browser` deep link. `03E`
needs `--scenario compile-error` (the typo is seeded by the backend).

Output lives in `.context/screens/05/` (gitignored): `actual/`, `paper/`,
`diff/` (heatmaps), `a11y/` (axe + accessibility tree), `logs/`, `report.html`
and `report.json`.
