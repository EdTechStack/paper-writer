# Issue 12 status

Lead branch: `basseterre/issue-12-orchestration` (workspace `basseterre`). Brief: `docs/plan/12-agent-brief.md`.
Run dir: `.context/12/run`. Designs: `.context/12/design`.

## Phase
Gate 1 passed (2026-12-26), gate 2 passed (2026-12-27, all boards; no amber on the preview page; Import card may move down).
Built, reviewed, and approved by the owner (2026-12-29, "create a PR"); pull request #41; `main` with Issue 11 (`d7ccebe`) is merged in. v0.10.0 was tagged on 2026-12-27 before this issue: it ships in the version after, and the new
Typst engine needs a components release then.

## Slices
| Slice | Wave | State | Branch |
|---|---|---|---|
| blocks-core | 1 | merged, review fixes too | `12/blocks-core` |
| letters | 1 | merged (52daf8e) | `12/letters` |
| blank-typst | 1 | merged (2026-12-27) | `12/blank-typst` |
| insert | 2 | merged (bb4ed07), reviewed | `12/insert` |
| save-sheet | 2 | merged, review fixes too | `12/save-sheet` |
| unfilled | 2 | merged, review round merged too (2e8608e) | `12/unfilled` |

## Owner decisions
2026-12-26, gate 1: all three steps in this run; blocks on this computer; fields start empty unless "Start with this text"; name "Block"; no
ready-made blocks; export asks and can go on; "Save as Block…" only in menus; English and German only, no other languages for now; go for
the plan with design first; no push and no pull request.

## Design
Row y 22120, artboard / Window: 19A `a36CK` / `a36CL` · 19B `a3757` / `a3758` · 19C `a37PA` / `a37RR` · 19D `a38JP` / `a38KM` ·
19E `a39BB` / `a39BC`. Changed: 03A `1LAY-0` / `1LAZ-0`, 00D `1QDP-0` / `1QDQ-0`. PNGs in `.context/12/design`.
Owner feedback 2026-12-26: one + button for chapter, figure and block (done). Approved 2026-12-27.

## Workers (started 2026-12-27)
Run from the local copy `.context/12/skill` (rules without push): `.context/12/skill/scripts/{launch.sh,sup.py}`, never the global ones.
| Slice | Port | Session |
|---|---|---|
| blocks-core | 1510 | ses_d491df2c6ffe1O4awh7IFhDrGI |
| letters | 1511 | ses_d491def34ffe3p0Z3LPpellbXj |
| blank-typst | 1512 | ses_d491dfff9ffebC72tFwjbc9T79 |
| insert | 1513 | ses_d476d423dffet5DakwwEKkRQxq |
| save-sheet | 1514 | ses_d476d42abffeRErcsaTxeoQmpS |
| unfilled | 1515 | ses_d475ce4b4ffeqDSvN3FYYjGFq7 |

2026-12-27: the Mac's battery ran empty and it restarted at 12:18; all three workers stopped. Resumed at 18:08 in the same sessions.
After a restart: `ps aux | grep 'opencode run'`, then `launch.sh .context/12/run <slice> <session> .context/12/skill/continue.md`.

## Found, not from this issue
Two tests fail the same way on `main` (`6b5c899`) when `TW_ENGINE_BIN` and `TW_COMPONENTS_MANIFEST` are set (without them they are skipped):
- `reexports_a_missing_milestone_pdf_from_its_version`: demo version v22 cites `ballard2020twotower`, which its document does not have.
- `export_pdf_pdfa_and_zip_end_to_end`: the file is called `Thesis.pdf`, expected `Thesis_v24.pdf`. Not clear yet: demo data or a real fault.
`main` for comparison: worktree `.context/tmp/12-base-main`.

## Final review (2026-12-28)

`/code-review high` gave 16 points; all fixed and merged (blocks-core, letters, insert), plus lead fixes for escaped field names
in the sheet, menu and editor. Checks on the result: fmt, clippy, bindings, typecheck, lint clean; UI 1156 pass; Rust: all pass
except the two tests that fail on `main` too (`reexports_a_missing_milestone_pdf_from_its_version`,
`export_pdf_pdfa_and_zip_end_to_end`). `markers_with_duplicate_values_and_part_pages` was our fault: the scan for empty fields
ran inside the engine loop and held up the next compile; it runs on the session timer now.

Pictures of 19A–19E (all states), 03A and 00D compared with the boards; 19A, 19B, 19C, 19E, 03A also with the release UI.

The new engine goes out as `ENGINE_REVISION` 1 (`make-manifest.py`): Typst's version stays 0.15.1, so without it installed apps would not see an update.
Open: that components release; in `ROADMAP.md` blocks move from In the works to Shipped with that app release.

## Owner's review (2026-12-29)
"Works nearly perfectly." One wish, done: a click on a skipped field selects it and Tab goes on from there, as right after the insert
(`insertFields.ts`: `enterField`, `restingField`). After reopening a file, equal names are not linked: the text does not say which
fields belong to one block.

Second report, a bug of ours: Select Field did nothing. The problem list closed first and then read its own props, which were gone
(`ProblemList.tsx`: read first, then close). It also hit a click on a row and Use System Fonts. The old test used fixed props, the new
one goes through the real host. Checked in the real window: Select Field, and Go to First Field from the Export sheet and the Export
page, all select the field, take typing and go on with Tab.

## `main` with Issue 11 merged in (2026-12-29)
Issue 11 replaced the New Project sheet by seven steps, so Blank Typst got what those need: a sample document and picture from
`write_ready_made_documents`, a place in the compile tests, and a sample page without a chapter heading (a blank page has none).
The new "Install package" fix needed an open editor; from the problem list there is none, so it uses the project now.
