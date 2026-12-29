# Issue 13 status

Lead branch: `tel-aviv/issue-13-orchestration` (workspace `tel-aviv`). Brief: `13-agent-brief.md`. Run dir: `tel-aviv/.context/13/run`.
Designs: `tel-aviv/.context/13/design`.

## Phase
Gate 1 passed (2026-12-26). Recording ⌘K and ⌘S is proved in the real app (brief, "Proved in the real app"). Gate 2 passed (2026-12-27): the owner approved 20A–20M; Navigation keys are teal, "Writing language" moves to New projects.
`main` with 0.10.0 is merged in, the contract is committed. Waves 1 and 2 are merged; wave 3 (`finish`) runs.

## Baseline
`.context/13/baseline`: 136 of 138 screens of `main`. `03E-tex` and `03M` timed out while the Mac was busy: take them again before the review.

## Owner decisions
See the issue file. Most important: one pull request, nothing pushed before the owner has seen the result, no feature code before gate 2.
The build folders of Issues 8, 9 and 10 stay (owner, 2026-12-26).

## Design agent
| Agent id | State |
|---|---|
| a79097b33db368d96 | 20A–20M shown to the owner; approved (2026-12-27), last touches done |

**Follow the rule, not the board:** ↩ is a fixed key (20A side frame shows it as used); section dots stand on the text's left edge (20A has one
2 px off); the computer's name comes from `~/lib/platform`, not from 20E. Old pictures: `.context/13/design/round1`.

## Slices
Worker rules without push: `.context/13/skill/scripts/{launch.sh,sup.py}`, never the global ones.

| Slice | Wave | Port | Session | State |
|---|---|---|---|---|
| map | 1 | 1541 | `ses_d490c6039ffeIgj4iCBDPBgso9` | merged (2026-12-27) |
| native | 1 | 1542 | `ses_d490c4d2affe605zAvXCSpOE6Y` | merged (2026-12-27) |
| settings-core | 1 | 1543 | `ses_d490c35c0ffeFVKToGH0kpxshV` | merged (2026-12-27) |
| feature-keys | 2 | 1544 | `ses_d475eaaf9ffedWBnciKMKWtg2f` | merged (2026-12-27) |
| settings-ui | 2 | 1545 | `ses_d476b7ec1ffe5QA3WCO3rP6ds4` | merged (2026-12-28) |
| keyboard-ui | 2 | 1546 | `ses_d4736488affeJDeywETF7BPFQy` | merged (2026-12-28) |
| finish | 3 | 1547 | (log) | merged twice (5e516e5); round 3: 11 findings of the second review |

## Notes for later slices
- `settings-ui`: New Project ignores `GeneralSettings.new_project_engine` and `new_project_backup` today (`NewProjectSheet` has them fixed); the page
  "New projects" needs them wired, in agreement with Issue 11. `spell_status_for(project_id)` exists as a service, without a command.
- `native` at the merge: an id the menu lacks, or a key the menu can't show (⌘Ü), must not stop the other menu keys; its test that reads the UI
  map must read `COMMANDS`.
- `keyboard-ui`: `keyboard_layout().keys` come in reading order, row by row (row lengths in the Rust doc comment); draw by order, not by code.
- `feature-keys`: ⌘B and the like in notes follow the `editor.*` commands.
