# Issue 11 status

Lead branch: `rabat/orchestrate-issue-11` (workspace `rabat`). Brief: `docs/plan/11-agent-brief.md`.
Run dir: `rabat/.context/11/run`. Designs: `rabat/.context/11/design`.

## Phase
Gate 1 passed (2026-12-26). Wave 0 (`insert`) and the design agent are running. Gate 2 open.

## Owner decisions
- 2026-12-26 (gate 1): all five steps in this run; step 1 as its own early pull request; page texts are rewritten when the style changes;
  all other recommendations of the plan accepted; field hints approved.
- 2026-12-26: push and open the pull request for step 1 when it is reviewed and green; the owner merges. Ask before anything later.
- 2026-12-26: the owner makes disk space. Never delete other workspaces' `target` folders.

## Slices
| Slice | Wave | Branch | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|
| insert | 0 | 11/insert | 1510 | | starting | |
| styles | 1 | 11/styles | 1511 | | waits for insert | |
| pages | 1 | 11/pages | 1512 | | waits for insert | |
| create | 1 | 11/create | 1513 | | waits for insert | |
| latex | 2 | 11/latex | 1514 | | waits for styles | |
| paste | 2 | 11/paste | 1515 | | waits for pages, gate 2 | |
| picker | 2 | 11/picker | 1516 | | waits for styles, gate 2 | |
| flow | 3 | 11/flow | 1517 | | waits for create, picker, gate 2 | |

## Notes
- `target/` and `components/dist` in `rabat` started as copies of the `sydney` ones (same source tree).
