# Issue 11 status

Lead branch: `rabat/orchestrate-issue-11` (workspace `rabat`). Brief: `docs/plan/11-agent-brief.md`.
Run dir: `rabat/.context/11/run`. Designs: `rabat/.context/11/design`.

## Phase
Final checks. Gate 1 passed (2026-12-26), gate 2 passed (2026-12-27). All nine slices are merged into the lead and tested together, with
`main` 0.10.0 (`flow` on 2026-12-28 as `773dfa6`). No worker runs, their worktrees are gone. Still to do: the owner's try-out, the pull request.
Checks 2026-12-28 after the last merge: clippy, typecheck, lint, UI tests (1255) and release build pass. Rust: only
`reexports_a_missing_milestone_pdf_from_its_version` and `export_pdf_pdfa_and_zip_end_to_end` fail, and they fail on `main` too; the timing
tests that failed under heavy load pass alone. Snapshots of the release build: all 103 screens.
Both are fixed on 2026-12-29: the Export page now names the file it writes (a version number only with a milestone), and the demo's old
versions have the entry they cite. The ACL template sets two columns, as its card says.
Review of the merged part (2026-12-28): 16 faults, all fixed by `latex` (`run/msg-latex-5.md`) and `paste` (`run/msg-paste-3.md`) and merged at 11:09.
Review of the `flow` part (2026-12-28 evening): 15 faults (focus jumped to the title while typing, no buttons in a small window, Try Again did
nothing, a second project on a double ⌘↩, …), all fixed in the lead with tests.
The model service failed in the night (23:56 to 05:01): the `flow` worker wrote nothing until it was restarted on 2026-12-28 10:01.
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
| latex | 2 | 11/latex | 1514 | ses_d491c108effeMMFQ30wNSnDDyz | merged with round 5 (review of the branch) | efeb3ab |
| fonts | 2 | 11/fonts | 1518 | ses_d491c1092ffecF3JYwKIpEc922 | merged | 46cb532 |
| paste | 2 | 11/paste | 1515 | ses_d4915a86fffeSePYLOzPUnLXez | merged with round 3 (review of the branch) | 1d3c9d7 |
| picker | 2 | 11/picker | 1516 | ses_d4915e52affeZTobhOhTPFI4JU | merged | b1dc750 |
| flow | 3 | 11/flow | 1517 | ses_d47847dbdffeFtseOkvVaTR6yu | merged with round 2 (21 points) and fixes in the lead | 773dfa6 |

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
- Open for later: own `.csl` files have no Replace/Remove command. After choosing another style in New Project
  the row of an own file is gone.
- `cargo xtask snap` now fails a screen that never reports ready (18C under load wrote a picture without its sheet and counted as fine).
- Owner try-out 2026-12-29: 18H shows one fixed page for both engines; 18I and 18M show the whole sample document (`PreviewPane` with `source`);
  the answer buttons and the "changed" marks are gone (also state 18L-changed); LaTeX pages are built live (one quick pass, then complete).
  Drag selection in Preview and reader uses one hit test (`~/lib/dragSelect`). Short Typst quotes are written as `#quote[…]` too.
- `ROADMAP.md`: move **Quote with the citation** in the release that ships it (the website is built from it).
