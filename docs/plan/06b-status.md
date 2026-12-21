# Issue 6b status

Lead branch: `windhoek/orchestrate-issue-06b` (workspace `windhoek`). Brief: `docs/plan/06b-agent-brief.md`.
Run dir: `windhoek/.context/06b/run` (env.sh, slices.tsv, prompts, logs, mon). Designs: `windhoek/.context/06b/design`.

## Phase
Gate 1 passed (2026-12-06). Gate 2 passed (2026-12-06): 6 boards approved (brief § Design). Contract committed (0bb7b0c). Wave 1 + adopt-ui merged (2026-12-06 18:40). Orchestrator fix 308a7a4: LaTeX review export went through the Typst diff host (unmarked fallback) → now latexdiff. Wave 2 running: export-history-ui, fixtures.

## Owner decisions
- 2026-12-06 (gate 1): adopt in place; Overleaf zip + git (token in Keychain); read-only foreign LaTeX → Set up sheet on
  open; open-licensed real fixtures; LaTeX rendered diff auto + cached; fast preview pdfLaTeX + XeLaTeX only.
- 2026-12-06: slice plan approved ("it is ok").
- 2026-12-06 (gate 2): all 6 boards approved; orchestrator's answers accepted (zip auto-starts, Change compiler hint line, marks in place, all kinds).

## Design agent
| Agent id | State |
|---|---|
| a4ac9170dc1d589bf | approved; small revision (00P zip button, 06A hint line) |

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| adopt | 1 | 06b/adopt | thesis-app/06b-adopt | 1510 | ses_db4cde7f2ffe434ZpThfKRoC6Y | merged | 8600fd2 |
| overleaf | 1 | 06b/overleaf | thesis-app/06b-overleaf | 1511 | ses_db4cde0eaffeuw73jcwbovuB46 | merged | fd8c9f5 |
| latexdiff | 1 | 06b/latexdiff | thesis-app/06b-latexdiff | 1512 | ses_db4cdd8dfffepG1tKn833ueiMV | merged | a0b20d8 |
| tex-export | 1 | 06b/tex-export | thesis-app/06b-tex-export | 1513 | ses_db4cdd137ffeyyqnuNPhPnGRq7 | merged | 0c8fc38 |
| fastpreview | 1 | 06b/fastpreview | thesis-app/06b-fastpreview | 1514 | ses_db4cdc5a9ffei51G2TR7eWhIbY | merged | 2ed0be4 |
| adopt-ui | 2 | 06b/adopt-ui | thesis-app/06b-adopt-ui | 1515 | ses_db48cfbffffePVGYtF64qdtdip | merged | 43432d1 |
| export-history-ui | 2 | 06b/export-history-ui | thesis-app/06b-export-history-ui | 1516 | ses_db30ea70affe6krP9H5nU0grZ6 | merged | 8e1aac1 |
| fixtures | 2 | 06b/fixtures | thesis-app/06b-fixtures | 1517 | ses_db30e9bdeffeF3OvekwvDrDnkf | merged | 65f06aa |

## Notes
- fastpreview (merged): pdfLaTeX 42 pp pause → preview p50 1141 / p95 1231 ms, cold full 5.2 s, 1 page re-rendered per edit, idle TeX 0. Format dump runs inline on the first draft (~1.9 s), not in the background. Orchestrator fix: old `.fmt` files pruned.
- adopt-ui: demo `path_display` shows `/private/tmp/...`; Overleaf has no abort command (Cancel closes, discards when the copy resolves).
- latexdiff: TeX component must ship `ulem`, `listings` (check pack list in review).
- fixtures (merged): 3 fixtures pass parity run (389 s). Fix: KOMA rejects \DocumentMetadata → pdfmanagement + \SetKeys. Worker saw latex-host build/view integration tests fail (page count) under shared load → verify in fresh target.
- 2026-12-07 review: all 8 slices merged. `/code-review high` → 10 findings + 3 notes, all fixed by the orchestrator with tests (own TeX for diffs/review, Overleaf round trip of our own zip, fast-preview key incl. local .cls/.sty + TeX binary + bad-format fallback, added chapters not 'unmarked', robust diff marks in section titles (new sections broke the build), Typst template folders with a .cls, per-key cached diff PDFs, initial commit skips TeX build products/backups, Esc during Set Up, unmarked note page ranges from the marked PDF, folder error text, real compiler label, CSS tokens). Diff marks now green underline / red strike like Typst.
- 2026-12-07 snapshots: all 17 6b deep links + 05A/06A/09A/00D Typst regressions render (night run blocked by the locked screen, redone after unlock). Fixed from the sweep: latexdiff's own listing marks contradicted the "aren't marked" note (now plain listing), Source bundle text said ".typ" on LaTeX, 06A-tex-menu never opened its menu. Review done; waiting for owner before PR.
- 2026-12-07 owner review fixes (`06b-owner-review-fixes.md`): slices fm-latex (Rust) + fm-latex-ui merged; lead fixes for appendix toggle, missing parts, two-line date, drag hint. Checks: 941 Rust tests, 967 UI tests, clippy/fmt/typecheck clean, lint 0 errors. Snapshots 04A-tex-foreign, 03A-tex-abstract, 04A-tex, 03A-tex, 04A good.
- 2026-12-08 owner review round 2 done (`06b-owner-review-fixes.md` § Round 2). Checks: 954 Rust tests, 972 UI tests,
  clippy/fmt/typecheck clean, lint 0 errors. Open owner question: parts on their own page (needs a Paper design first).
  Owner approved PR + merge.
