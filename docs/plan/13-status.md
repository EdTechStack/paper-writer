# Issue 13 status

Lead branch: `tel-aviv/issue-13-orchestration` (workspace `tel-aviv`). Brief: `13-agent-brief.md`. Run dir: `tel-aviv/.context/13/run`.
Designs: `tel-aviv/.context/13/design`.

## Phase
Gates 1 (2026-12-26) and 2 (2026-12-27) passed. All slices and three rounds of `finish` are merged. Reviewed and proved on the Mac
(2026-12-29), reviewed by the owner. Pull request #42 is open; merge and release wait for the owner's word.

## Proofs (Mac, 2026-12-29, lead `12a9f4f`)
| What | Result |
|---|---|
| Rust | fmt, clippy, 1142 tests pass (5 ignored), bindings unchanged |
| UI | typecheck, lint (0 errors), 1261 tests, bundle 0.88 MB of 1.20 MB |
| Every changeable command with real key presses (new key, old key, reset) | 69 of 69 |
| ⌘W in Preview, Notes, About, Acknowledgements; with an own key | each closes alone, the main window stays |
| ⌘E for Export PDF, restart | works, menu and labels follow |
| All screens without any shortcut | 159 screens, no hole |
| Pictures against `main` | 143 taken; only wanted differences (or time, version, path) |
| Boards 20A–20M, release-like build | match; 8 of 8 bundled screens |
| Speed | Settings 34 ms, shortcuts page 65 ms (budget 100); key handler 0.23 µs (`main` 0.38 µs) |
| Windows code on the Mac (`cargo xwin clippy`) | passes (before the last, Mac-only Rust change) |

## Owner review (2026-12-29)
Likes Settings a lot. Changed on request, so these win over the boards 20A–20G: every Settings page stays below the toolbar row (52 px,
window buttons free); width and height grow together; key outlines and legend at 22 % / 55 % of the group's colour; keys light up in
the full ⌘ blue while pointing at a key or row (a row shows exactly its keys); the right ⌘ ⌥ ⇧ (Ctrl, Shift on a PC) only get a blue outline; the pointer does nothing while new keys are pressed;
the filter is the same field as "Search settings".

## Merge with Issues 11 and 12 (2026-12-30)
Both were merged into `main` first. Beyond the text conflicts: "Insert Block…" and "Save as Block…" are changeable commands (menu bar
too), ⇧⌘V is a fixed key ("Paste as plain text"), the default citation style on New projects uses Issue 11's picker, and New Project
takes engine and backup from Settings › New projects. `new_project_engine` is unset until chosen there; until then the last project or
the onboarding answer decides, as Issue 11 planned.

## Open
- Real Windows and Linux keyboards by hand. Tests and pictures of both systems run in CI and were looked at (2026-12-29).
- US and AZERTY on the Mac: only by tests with their layouts; ABC-QWERTZ was tried for real.
- When the system can't name the layout, the picture shows US labels; it does not learn from pressed keys yet.
- Old, not from this issue: `03M` never reaches "Installing…" in its picture, also on `main`.

## Found late
While ⌘ is held, WebKit leaves Shift out of `event.key`: ⌘/ on a German keyboard arrives as "7". `printedKey()` (`keyText.ts`) puts
it right from the system's layout. The same bug is in 0.10.0.

## Baseline
`.context/13/baseline`: 136 of 138 screens of `main`. `03E-tex` and `03M` timed out while the Mac was busy: take them again before the review.

## Owner decisions
See the issue file. Most important: one pull request (opened on the owner's word, 2026-12-29), no feature code before gate 2.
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
| finish | 3 | 1547 | (log) | merged (2026-12-29), three rounds |

## Notes for later slices
- `settings-ui`: New Project ignores `GeneralSettings.new_project_engine` and `new_project_backup` today (`NewProjectSheet` has them fixed); the page
  "New projects" needs them wired, in agreement with Issue 11. `spell_status_for(project_id)` exists as a service, without a command.
- `native` at the merge: an id the menu lacks, or a key the menu can't show (⌘Ü), must not stop the other menu keys; its test that reads the UI
  map must read `COMMANDS`.
- `keyboard-ui`: `keyboard_layout().keys` come in reading order, row by row (row lengths in the Rust doc comment); draw by order, not by code.
- `feature-keys`: ⌘B and the like in notes follow the `editor.*` commands.
