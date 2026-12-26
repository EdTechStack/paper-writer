# Issue 11 status

Lead branch: `rabat/orchestrate-issue-11` (workspace `rabat`). Brief: `docs/plan/11-agent-brief.md`.
Run dir: `rabat/.context/11/run`. Designs: `rabat/.context/11/design`.

## Phase
Gate 1 passed (2026-12-26). Wave 0 (`insert`) and wave 1 (`styles`, `pages`, `create`, all without new screens) are running.
Designs are drawn and checked; gate 2 (owner approval) is open.

## Owner decisions
- 2026-12-26 (gate 1): all five steps in this run; step 1 as its own early pull request; page texts are rewritten when the style changes;
  all other recommendations of the plan accepted; field hints approved.
- 2026-12-26: push and open the pull request for step 1 when it is reviewed and green; the owner merges. Ask before anything later.
- 2026-12-26: the owner makes disk space. Never delete other workspaces' `target` folders.

## Slices
| Slice | Wave | Branch | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|
| insert | 0 | 11/insert | 1510 | ses_d4c056aa3ffeTvUFkvk2zXjB8o | fixes in and reviewed, full checks running | 4fd4f73 |
| styles | 1 | 11/styles | 1511 | ses_d4bf3085bffe3qQgT1psoq4N7y | running | |
| pages | 1 | 11/pages | 1512 | ses_d4bf309a3ffe40WCYofbRViGhF | review fixes sent | ffe4ad5 |
| create | 1 | 11/create | 1513 | ses_d4bf308b3ffeBDV2gw6RJtd9r2 | running | |
| latex | 2 | 11/latex | 1514 | | waits for styles | |
| paste | 2 | 11/paste | 1515 | | waits for pages, gate 2 | |
| picker | 2 | 11/picker | 1516 | | waits for styles, gate 2 | |
| flow | 3 | 11/flow | 1517 | | waits for create, picker, gate 2 | |

## Design agent
`ada17e097254f0921` (Sonnet, boards drawn 2026-12-26). All revisions go to this agent.

## Notes
- `target/` and `components/dist` in `rabat` started as copies of the `sydney` ones (same source tree).
- Contracts of `insert` (b261090) are merged into the lead; wave 1 starts from there.
- `insert` review 2026-12-26: 9 fixes sent (`run/msg-insert.md`), worst: APA default broke new LaTeX theses.
- Boards (page "Full Design", y 20880): 18A a36OF, 18B a36OG, 18C a36OH, 18D a36OI, 18E a36OJ, 18F a36OK, 18G a36OL, 18H a36OM, 18I a36ON,
  18J a36OO, 18K a36OP, 18L a36OQ; changed in place: 08A 2623-0, 03I 1ZRC-0.
