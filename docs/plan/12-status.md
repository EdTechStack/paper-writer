# Issue 12 status

Lead branch: `basseterre/issue-12-orchestration` (workspace `basseterre`). Brief: `docs/plan/12-agent-brief.md`.
Run dir: `.context/12/run`. Designs: `.context/12/design`.

## Phase
Gate 1 passed (2026-12-26). Boards 19A-19E, 03A and 00D are drawn (2026-12-26) and wait for the owner (gate 2).
Nothing is built before that. Nothing is pushed.

## Slices
| Slice | Wave | State | Branch |
|---|---|---|---|
| blocks-core | 1 | waits for gate 2 | `12/blocks-core` |
| letters | 1 | waits for gate 2 | `12/letters` |
| blank-typst | 1 | waits for gate 2 | `12/blank-typst` |
| insert | 2 | waits for blocks-core | `12/insert` |
| save-sheet | 2 | waits for blocks-core | `12/save-sheet` |
| unfilled | 2 | waits for blocks-core, letters | `12/unfilled` |

## Owner decisions
2026-12-26, gate 1: all three steps in this run; blocks on this computer; fields start empty unless "Start with this text"; name "Block"; no
ready-made blocks; export asks and can go on; "Save as Block…" only in menus; English and German only, no other languages for now; go for
the plan with design first; no push and no pull request.

## Design
Row y 22120, artboard / Window: 19A `a36CK` / `a36CL` · 19B `a3757` / `a3758` · 19C `a37PA` / `a37RR` · 19D `a38JP` / `a38KM` ·
19E `a39BB` / `a39BC`. Changed: 03A `1LAY-0` / `1LAZ-0`, 00D `1QDP-0` / `1QDQ-0`. PNGs in `.context/12/design`.
Open: does the preview page colour empty fields (needs their places from the engine), or show plain text like the PDF?
Owner feedback 2026-12-26: one + button for chapter, figure and block. Sent to the design agent. The other boards are not approved yet.
