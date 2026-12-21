# Issue 4 (revised): status

Brief: `docs/plan/04-agent-brief.md`. Spec: `docs/plan/04-history-versioning-github.md`. The first plan's run
(PR #9) is logged in `04-first-plan-status.md` / `04-first-plan-agent-brief.md`.

## Phase
**Review done 2026-11-23 02:30.** All 8 slices + integrate merged; clippy clean, cargo test 625/625 (fresh target), UI typecheck, vitest 588/588 (one flaky PreviewPane timing test passes on rerun), lint 0 errors; 24 deep links snapshotted (`.context/screens/04/`). (Earlier: design gate 2 + wave 1 backend) (started 2026-11-22). Run dir `.context/04/run` (env.sh, slices.tsv, prompts, logs). Lead branch `pretoria/history-redesign-remove-sharing` (= main + PR #9 + Issue 4b).

## Owner decisions
- 2026-11-22: build everything in the spec. History redrawn: area content looks like its home screen, timeline in a
  slim right column, clock button in Write/Notes/Library/Reader + sidebar History. Papers history = Reader style.
  Sharing removed from app and Paper. Gate 1 approved ("Go").
- 2026-11-22: **owner approved all Issue 4 artboards** (gate 2), see brief "Design". No Changes|Paper toggle; file names hidden in restore; handle `lena`; black milestone flag.

## Design
| Agent | State |
|---|---|
| design (Opus, medium) | approved; label fix-up to §16 in progress |

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| vcs-areas | 1 | 04/vcs-areas | ~/conductor/workspaces/thesis-app/04-vcs-areas | 1510 | ses_dfcad0865ffeMfGMW30HLnee2P | merged 2026-11-22 21:45 | 9d661fb |
| restore-migrate | 1 | 04/restore-migrate | ~/conductor/workspaces/thesis-app/04-restore-migrate | 1511 | ses_dfcacf1c0ffetMyinLk92Ka3rC | merged 2026-11-22 20:40 (store migrations renumbered 0007 unshare, 0008 history_area) | 895de5d |
| backup-sync | 1 | 04/backup-sync | ~/conductor/workspaces/thesis-app/04-backup-sync | 1512 | ses_dfcace614ffeMWHGivLCm7Rc25 | merged 2026-11-22 22:00 | 54424c2 |
| unshare | 1 | 04/unshare | ~/conductor/workspaces/thesis-app/04-unshare | 1513 | ses_dfcacfd82ffeJFn26rvh4hp3Mc | merged 2026-11-22 18:25 | 2013276 |
| pdfs | 2 | 04/pdfs | ~/conductor/workspaces/thesis-app/04-pdfs | 1514 | ses_dfbe5a018ffeaqxoB2qfcx0tQ2 | merged 2026-11-22 21:10 (review: 02D/02E show Abernathy paper note; 02E page small) | 13283e7 |
| seed | 2 | 04/seed | ~/conductor/workspaces/thesis-app/04-seed | 1515 | ses_dfb30df31ffeDWXFxP9WFQtIzS | merged 2026-11-22 23:05 | e0426a1 |
| history-ui | 2 | 04/history-ui | ~/conductor/workspaces/thesis-app/04-history-ui | 1516 | ses_dfb30ee6dffepyqUbNz67VoOBS | merged 2026-11-23 00:00 | 130cb07 |
| backup-ui | 2 | 04/backup-ui | ~/conductor/workspaces/thesis-app/04-backup-ui | 1517 | ses_dfb174573ffeIFGQrVi7KVjLoB | merged 2026-11-22 23:00 (added ExportOptions.diff_base) | 6d62469 |
| integrate | review | 04/integrate | ~/conductor/workspaces/thesis-app/04-integrate | 1518 | ses_dfa80168effe0PlPAG8IpPJR3A | merged 2026-11-23 01:50 | 1cd030e |

## Known gaps / follow-ups
- Demo PDFs are generated placeholder pages, so the Papers history page (05G) shows small type vs the hand-drawn artboard.
- Autosave ~53 ms per area in a debug build (budget 50 ms); re-measure in release (Issue 5).
- Real GitHub manual pass (push, clone, Open from GitHub) still owed by the owner (spec §17).
- `version_on_export` still exists in the manifest/settings model (ignored); remove in Issue 5.
- Flaky: `typst-engine` inproc PDF /ID test and UI `PreviewPane` click test pass on rerun.

## Issue 4c (owner review fixes, 2026-11-23)
Spec `docs/plan/04c-owner-review-fixes.md`. Owner answers: "saving after 10 s" = history autosave point (disk save
stays immediate); paper notes must show in History → Notes (move them into the Notes area). Clock buttons removed.
| Slice | Branch | Worktree | Port | Session | State |
|---|---|---|---|---|---|
| reader | 04c/reader | ~/conductor/workspaces/thesis-app/04c-reader | 1522 | ses_df7ed0f92ffeHOW3WC3ukhpXB4 | merged 14:45 (ff31361) |
| history-fix | 04c/history-fix | ~/conductor/workspaces/thesis-app/04c-history-fix | 1523 | ses_df7ed23b9ffeQenUfNv3QZ3DxE | merged 14:55 (141fede) |
| write-perf | 04c/write-perf | ~/conductor/workspaces/thesis-app/04c-write-perf | 1524 | ses_df7ed3a83ffe3rZAsUSZJPUAVG | merged 14:50 (aa15b0b) |
| paper-notes | 04c/paper-notes | ~/conductor/workspaces/thesis-app/04c-paper-notes | 1525 | ses_df7ed2f84ffe3oVlZ3bsLLUQog | merged 15:25 (9c33c56) |

**4c done 2026-11-23 15:50.** All 4 slices merged; fmt + clippy clean; cargo test 629 + fixed summarize title (spec §3.1 "Edited <title>"), app 166, tw-demo 28; UI typecheck, vitest 591/591, lint 0 errors. Snapshots of 05F, 05G, 05H, 03A, 07A, 01A, 02A, 02C refreshed.
| freeze (round 2) | 04c/freeze | ~/conductor/workspaces/thesis-app/04c-freeze | 1526 | ses_df70dc1c2ffeowcS7h4JeQz33y | merged 20:35 (581f8e7) |

**4c round 2 done 2026-11-23 20:40.** fmt + clippy clean; cargo test 632/632; vitest 595/595; typecheck ok. Write typing: 0 gaps > 100 ms (was 5, max 572 → 27 ms). Note/margin stalls not reproduced by the probe; owner to retest.
