# Issue 11 status

Lead branch: `rabat/orchestrate-issue-11` (workspace `rabat`). Brief: `docs/plan/11-agent-brief.md`.
Run dir: `rabat/.context/11/run`. Designs: `rabat/.context/11/design`.

## Phase
Gate 1 passed (2026-12-26), gate 2 passed (2026-12-27). `insert`, `pages`, `styles`, `create` are merged and tested together. Running: `latex`, `fonts`,
`picker`, `paste`. Then `flow`.
Pull request for step 1: the owner said no to opening it with their login. Branch `11/insert` is pushed; ask again only at the end.

## Owner decisions
- 2026-12-26 (gate 1): all five steps in this run; step 1 as its own early pull request; page texts are rewritten when the style changes;
  all other recommendations of the plan accepted; field hints approved.
- 2026-12-26: push and open the pull request for step 1 when it is reviewed and green; the owner merges. Ask before anything later.
- 2026-12-26: the owner makes disk space. Never delete other workspaces' `target` folders.

- 2026-12-27 (gate 2): see "Owner decisions (gate 2)" in the brief.

## Slices
| Slice | Wave | Branch | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|
| insert | 0 | 11/insert | 1510 | ses_d4c056aa3ffeTvUFkvk2zXjB8o | merged | 4fd4f73 |
| styles | 1 | 11/styles | 1511 | ses_d4bf3085bffe3qQgT1psoq4N7y | merged, review fixes go to `latex` | 05c6232 |
| pages | 1 | 11/pages | 1522 | ses_d4bf309a3ffe40WCYofbRViGhF | merged with round 2 (automatic numbers) | 65103e5 |
| create | 1 | 11/create | 1513 | ses_d4bf308b3ffeBDV2gw6RJtd9r2 | merged | f682a6e |
| latex | 2 | 11/latex | 1514 | ses_d491c108effeMMFQ30wNSnDDyz | running | |
| fonts | 2 | 11/fonts | 1518 | ses_d491c1092ffecF3JYwKIpEc922 | running | |
| paste | 2 | 11/paste | 1515 | ses_d4915a86fffeSePYLOzPUnLXez | running | |
| picker | 2 | 11/picker | 1516 | ses_d4915e52affeZTobhOhTPFI4JU | running | |
| flow | 3 | 11/flow | 1517 | | waits for picker, fonts | |

## Design agent
`ada17e097254f0921` (Sonnet, boards drawn 2026-12-26). All revisions go to this agent.

## Notes
- `target/` and `components/dist` in `rabat` started as copies of the `sydney` ones (same source tree).
- Contracts of `insert` (b261090) are merged into the lead; wave 1 starts from there.
- `insert` review 2026-12-26: 9 fixes sent (`run/msg-insert.md`), worst: APA default broke new LaTeX theses.
- Boards (page "Full Design", y 20880): 18A a36OF, 18B a36OG, 18C a36OH, 18D a36OI, 18F a36OK, 18G a36OL, 18H a36OM, 18I a36ON, 18M a3OVA,
  18J a36OO, 18K a36OP, 18L a36OQ; changed in place: 08A 2623-0, 03I 1ZRC-0.
- Review of `styles` and `create` (2026-12-27): `create` would have dropped the bibliography of BibTeX documents that use `\include` (fixed in the lead);
  new MLA projects used Typst's own MLA style (fixed in the lead); style change is not atomic (goes to `latex`).
- **Shared `CARGO_TARGET_DIR` mixes the crates of different worktrees** (same names, older files count as fresh). Every slice now has its own copy
  (`cp -Rc rabat/target`). In the lead: touch the sources after a merge before trusting a result.
- Typst itself prints some reference lists wrongly (same in 0.9.0): theses without the university, APA and Chicago repeat the book title of a
  chapter, Chicago and MLA call a conference paper with a volume a special issue, "(2021,)" in APA for a source with only a year on the web.
- Worktrees of merged slices (`insert`, `styles`, `create`, `pages`) are removed; their reports are in `.context/11/`. Watch the disk: stop below 45 GB.
