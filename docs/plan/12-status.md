# Issue 12 status

Lead branch: `basseterre/issue-12-orchestration` (workspace `basseterre`). Brief: `docs/plan/12-agent-brief.md`.
Run dir: `.context/12/run`. Designs: `.context/12/design`.

## Phase
Gate 1 passed (2026-12-26). Design in Paper is running. Nothing is built before gate 2. Nothing is pushed.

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
