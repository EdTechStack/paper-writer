# Issue 11 status

Lead branch: `rabat/orchestrate-issue-11` (workspace `rabat`). Brief: `docs/plan/11-agent-brief.md`.
Run dir: `rabat/.context/11/run`. Designs: `rabat/.context/11/design`.

## Phase
Gate 1 passed (2026-12-26), gate 2 passed (2026-12-27). Everything except `flow` is merged and tested together, with `main` 0.10.0.
`flow` is built; review round 2 (`run/msg-flow-2.md`, 21 points) is running since 2026-12-27 23:43. Then: merge, review of the whole branch,
full checks, snapshots, docs, the owner's try-out.
Review of the merged part (2026-12-28): 16 faults, fixed by `latex` (`run/msg-latex-5.md`) and `paste` (`run/msg-paste-3.md`), running since 10:02.
The model service failed in the night (23:56 to 05:01): the `flow` worker wrote nothing until it was restarted on 2026-12-28 10:01.
GitHub works again; the lead, `fonts` and `flow` are pushed.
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
| latex | 2 | 11/latex | 1514 | ses_d491c108effeMMFQ30wNSnDDyz | merged; round 5 (review of the branch) running | 08bab15 |
| fonts | 2 | 11/fonts | 1518 | ses_d491c1092ffecF3JYwKIpEc922 | merged | 46cb532 |
| paste | 2 | 11/paste | 1515 | ses_d4915a86fffeSePYLOzPUnLXez | merged; round 3 (review of the branch) running | 08bab15 |
| picker | 2 | 11/picker | 1516 | ses_d4915e52affeZTobhOhTPFI4JU | merged | b1dc750 |
| flow | 3 | 11/flow | 1517 | ses_d47847dbdffeFtseOkvVaTR6yu | review round 2 running | fb4a1a8 |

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
- 2026-12-27: all workers were paused because the disk was down to 34 GB; own build folders deleted, 193 GB free after that. Resume messages: `run/msg-<slice>-2.md`.
- 2026-12-27: `main` at v0.10.0 (`6b5c899`) is merged into the lead. The release has nothing of Issue 11.
- A Tauri command must not have an argument called `package` (reserved word in JavaScript): `latex_install_package` takes `package_name`.
- 2026-12-27 18:10: `latex`, `picker`, `fonts`, `paste` merged (`397db89`); UI 1177 tests pass. The run stood still from 14:01 to 18:06 because the lead's session had ended.
- Old thesis projects: a shipped `twthesis.sty` is updated when the style changes (Undo puts it back); a changed one is never touched.
- Open for later: own `.csl` files have no Replace/Remove command. GitHub can't be reached from this Mac (DNS), nothing since `c10dd4a` / `239d573` / `8fba0fe` is pushed.
