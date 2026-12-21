# Issue 6 status

Lead branch: `berlin/orchestrate-issue-06` (workspace `berlin`). Brief: `docs/plan/06-agent-brief.md`.
Run dir: `berlin/.context/06/run` (env.sh, slices.tsv, prompts, logs, mon). Designs: `berlin/.context/06/design`.

## Phase
Gate 1 passed (2026-12-05). Contract committed (6c50bcf). Wave 1 running (5 workers). Gate 2 passed: owner approved all 10 boards (Paper page "Consistency pass", node ids in the brief). All 12 slices + integrate merged (a6382e0, 2026-12-06 01:05). Review: `/code-review high` → 10 findings + 4 design notes → `fixes` slice (prompt `.context/06/run/prompts/fixes.md`). Full checks in fresh target `thesis-app/.review-target-06` on a6382e0: fmt/clippy/tests (834 pass, 0 fail)/UI (934) green. `fixes` merged (1ac4f90): all 14 items fixed with tests. Snapshots of all 12 LaTeX deep links + 7 Typst regression screens match the boards (`.context/06/review/screens`). Orchestrator fix: a missing package offline/own-TeX now shows one located error instead of the TeX cascade. Review done → gate 3.
Shared dev TeX: `thesis-app/.tex-dev/TinyTeX` (TinyTeX-1 v2026.12.04 + thesis packages) = `TW_TEX_ROOT`.

## Owner decisions
- 2026-12-05 (gate 1): split Issue 6 → 6 + 6b (`06b-latex-import-review.md`).
- 2026-12-05: D1–D8 approved as recommended.
- 2026-12-05: until 6b, foreign LaTeX folders open read-only as today.
- 2026-12-05: Export for LaTeX = PDF + Source zip; PDF/A + Supervisor review hidden until 6b (no "Coming soon").
- 2026-12-05: CI diet + red-CI fix = own slice in wave 1.
- 2026-12-05: owner freed disk space (67 GB free).
- 2026-12-05: slice plan + artboard list approved ("Go").
- 2026-12-05 (gate 2): owner approved all 10 designs (checked in Paper); boards stay on page "Consistency pass".

## Notes
- texlive: real component size 205 MB download / 544 MB installed (designs say ≈ 110 MB; UI shows manifest sizes). `acl.sty` not in TeX Live → templates-tex ships it if licensed.

- ci: `ci: full` label only works if set before the push (no `labeled` trigger). Kept: `labeled` would rerun all macOS jobs on any label; use workflow_dispatch instead.

- doc-tools: LaTeX facade tests + spell `latex_prose_is_checked` are `#[ignore]` until latex-tools merges → un-ignore at that merge.

- latex-build: full pass runs when the last edit is ≥ 2 s old → write-latex schedules the follow-up compile (resumed with these notes, `msg-write-latex.md`). Box warnings are `Severity::Warning` (protocol has no Info).

- write-latex: store migration 0011 (`read_only`). Gap: `tw-mode`/`tw-link-color` export wrapper missing (`LatexHost::ExportPdf` ignores `inputs`) → fix in review/integrate. Project create uses LuaLaTeX/biber default until templates-tex merges.

- seed: smoke PASS (seminar paper editable, 12 pp pdfLaTeX, bib resolved); its clippy/tests did not run (lock) → run in review. Demo paper has 5 chapters (artboard), scenario typo `\autocitee` (artboard).

- templates-tex: ACL = self-written look-alike (no acl.sty in TeX Live). Integration gap: project create must carry `Scaffold.main`/`Scaffold.latex` into `ProjectFiles`/`Project::create` (write-latex side) → integrate.

- editor-ui: 03M/03M-offline need a backend scenario hook (installing/offline) → integrate. 03A-tex snapshot vs design: "New chapter"/"Chapter 3" instead of section labels for the article seminar paper, outline sub-item "3.1 Dense Retrieval" wrong level, project card title "Seminar Paper / Report" → review.
- Export `tw-mode`/`tw-link-color` wrapper: §7 marked → 6b except PDF + source zip; check page ranges in LaTeX export in review.

- Orchestrator fix 21bd774: project create uses `Scaffold.main/latex`. latex-view gaps (ProjectIndex default, ListFonts) + 03M scenarios + article wording + export page ranges → `integrate` slice.

- settings-ui: 04A-tex citation style shows raw `authoryear` (board: "Author–year (Hoffmann 2026)"); shell-escape alert uses shared warning glyph, not the board's shield icon → review.
- 2026-12-05 20:47–23:12: Mac slept (only `caffeinate -d` ran) → all workers idle; now `caffeinate -dims`.

- setup-ui: 00D subtitle "4 of 8" (Plain Report counts) fine. Orchestrator bee1b52: removed last LaTeX "on the way" copy (import-folder error, dev gallery tooltip).

- 2026-12-06 01:10: disk hit 14 GB free again (workers' private targets ~75 GB) → deleted. Brief future workers: no private CARGO_TARGET_DIR copies, or delete them before reporting.

## Design agent
| Agent id | State |
|---|---|
| a20a516d4a5b31670 | done, approved |

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| ci | 1 | 06/ci | thesis-app/06-ci | 1510 | ses_db9360343ffeXO3GyULFcjvjJv | merged | 3ae8591 |
| latex-tools | 1 | 06/latex-tools | thesis-app/06-latex-tools | 1511 | ses_db935fc49ffefwZYTy1zDiYCGo | merged | 9e43e59 |
| doc-tools | 1 | 06/doc-tools | thesis-app/06-doc-tools | 1512 | ses_db935f473ffe5k69HOeXKXg0h4 | merged | a63fdb7 |
| texlive | 1 | 06/texlive | thesis-app/06-texlive | 1513 | ses_db935ec95ffeMwk3vKJw6WXXd3 | merged | 087c515 |
| latex-build | 1 | 06/latex-build | thesis-app/06-latex-build | 1514 | ses_db935dda2ffe0E8pjYdxml107N | merged | 8ac442c |
| latex-view | 2 | 06/latex-view | thesis-app/06-latex-view | 1518 | ses_db8df0384ffelogR8c4LLlEy7k | merged | abc931b |
| templates-tex | 2 | 06/templates-tex | thesis-app/06-templates-tex | 1515 | ses_db90670aaffeTBZEumeQyxLKx4 | merged | 2c9760f |
| write-latex | 2 | 06/write-latex | thesis-app/06-write-latex | 1517 | ses_db8e1458bffesmy15pVM5aS175 | merged | 5e868dd |
| seed | 2 | 06/seed | thesis-app/06-seed | 1516 | ses_db8f934cfffeOezyQH6kvFfiGb | merged | df64430 |
| editor-ui | 3 | 06/editor-ui | thesis-app/06-editor-ui | 1520 | ses_db8975275ffeCfWp2wjWQLX53T | merged | 90567af |
| setup-ui | 3 | 06/setup-ui | thesis-app/06-setup-ui | 1519 | ses_db8b7a1e1ffe8fA94FF3HaW7La | merged | 67b476b |
| integrate | 3 | 06/integrate | thesis-app/06-integrate | 1522 | ses_db85ec50affeDf9OLsJQcIw2xh | merged | db1ff6d |
| fixes | 4 | 06/fixes | thesis-app/06-fixes | 1523 | ses_db751e545ffeAbQH1UZ90mmM1T | merged | d51b44e |
| settings-ui | 3 | 06/settings-ui | thesis-app/06-settings-ui | 1521 | ses_db87c7131ffev52ZX3puJbWqtR | merged | 7493fef |

- Review gaps (not fixed): 03M offline card sits on the `\usepackage` line in main.tex (where TeX stops), board shows it on the line that uses the package. 03M status bar lacks "Preview updates when it's ready". 03E-tex shows 37 warnings (seed boxes).
