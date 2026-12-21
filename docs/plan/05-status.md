# Issue 5: status

Brief: `docs/plan/05-agent-brief.md`. Spec: `docs/plan/05-polish-performance-release.md` (§1–§5, §10).
Split-off: `docs/plan/07-release-open-source.md` (was 05c). Run dir `.context/05/run` (lead worktree `baghdad`).

## Phase
**Review done 2026-11-24 23:30** (lead `baghdad/orchestrate-issue-05`). All 9 slices + integrate + fidelity merged. Checks: fmt + clippy clean; cargo test 676/676 (PDFium thumbnail test needs an idle machine); vitest 718/718; lint 0 errors. Design harness: 3/75 ≤ 0.02 (00A, 00D, 11B), 72 documented exceptions (real Typst/PDF text vs mock copy, state boards, Münster). Orchestrator fix at merge: thumbnails render on a cache miss again (async twthumb); duplicate 00L banner removed.

## Owner decisions
- 2026-11-24: all 9 Issue 5 artboards approved; Shortcuts = ⇧⌘/; "GitHub sign-in expired"; Show log = Finder; Show details = small sheet; search hides non-matching rows.
- 2026-11-23: no Apple Developer ID (ad-hoc signed, "Open Anyway" steps); source repo goes public → one repo for
  code + releases. Issue 5 split: 5 = polish/perf/a11y/errors, 5b = icon + release + docs (first beta for testers,
  free updater + minisign keys). Windows postponed until after the first Mac release.
- 2026-11-23: full design check (screen-diff + DSSIM) on every artboard with a deep link; frame-timing probes
  instead of video; `t()` catalog now; automated a11y checks, owner does VoiceOver by hand; reference machine =
  this M1 Pro 16 GB. New Paper designs: crash banner, repair banner + Locate…, Keyboard Shortcuts sheet, missing
  empty states + inline errors. 9-slice split approved ("Go").

## Design
| Agent | State |
|---|---|
| design (Opus, medium) | 9 artboards drawn (00L 1GMM-0, 03L 1GYK-0, 00M 1GSL-0, 12A 1HB6-0, 00S 1HSW-0, 01S 1HXR-0, 07S 1I2M-0, 09S 1I7H-0, A11Y 1IT1-0); approved 2026-11-24 |

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| harness | 1 | 05/harness | ~/conductor/workspaces/thesis-app/05-harness | 1510 | ses_df59f60b2ffeUlIWPah44X2K5u | merged 2026-11-24 01:10 (65 screens: 1 pass, worst 02C 0.90; axe 2651 violations) | d8c33df |
| perf-core | 1 | 05/perf-core | ~/conductor/workspaces/thesis-app/05-perf-core | 1511 | ses_df59f60edffeuYQaW2vZLJcMGb | round 2 merged 2026-11-24 02:25 (first paint 376 ms, interactive 498, warm compile 11 ms, autosave 45 ms, DMG 16.2 MiB, idle 0 %) | e567787 |
| bench | 1 | 05/bench | ~/conductor/workspaces/thesis-app/05-bench | 1512 | ses_df59f60e0ffeDwGEBim3Gjh4ii | merged 2026-11-24 01:50 | 391d867 |
| resilience | 1 | 05/resilience | ~/conductor/workspaces/thesis-app/05-resilience | 1513 | ses_df59f60b3ffe7hFadwUf189EqT | backend merged 2026-11-24 00:55 (kill-loop 50/50); round 2 merged 2026-11-24 11:20 (00L/03L banners + details sheet) | 97db7ad |
| a11y-core | 1 | 05/a11y-core | ~/conductor/workspaces/thesis-app/05-a11y-core | 1514 | ses_df59f60dfffeDuaHbtYDr6sAq8 | round 1 merged 2026-11-24 00:40 (12A/A11Y restyle waits for approval) | fdee622 |
| area-shell | 2 | 05/area-shell | ~/conductor/workspaces/thesis-app/05-area-shell | 1515 | ses_df3638d71ffex38PGMh9HKLFty | merged 2026-11-24 12:50 (traffic-light mask, ⇧⌘/ 12A, 00M Locate, 00S, ⌘K 1 call/key; duplicate 00L banner removed at merge) | 622770c |
| area-write | 2 | 05/area-write | ~/conductor/workspaces/thesis-app/05-area-write | 1516 | ses_df3638d73ffeHADgMdaRm3RMJT | merged 2026-11-24 10:45 (09S 0.58→0.17, 06A 0.48→0.36; preview drops 42→7; key→paint p50 11) | |
| area-research | 2 | 05/area-research | ~/conductor/workspaces/thesis-app/05-area-research | 1517 | ses_df3638d70ffeK350Xce0ZNOHDG | merged 2026-11-24 12:15 (reader leak fixed: soak +280 MB plateau; 01A 0.78→0.43; 01S/07S built) | 54d168a |
| integrate | review | 05/integrate | ~/conductor/workspaces/thesis-app/05-integrate | 1521 | ses_df2976bd5ffeDxeOJ6AGxboZTA | merged 2026-11-24 18:25 (13 review items fixed + tests; perf re-measure by orchestrator) | 383eb2e |
| fidelity | review | 05/fidelity | ~/conductor/workspaces/thesis-app/05-fidelity | 1522 | ses_df25af9e9ffelOHG1GoEs6BC1b | merged 2026-11-24 22:30 (3/75 pass; seed = design; every exception has a reason) | effb2d0 |
| area-history | 2 | 05/area-history | ~/conductor/workspaces/thesis-app/05-area-history | 1519 | ses_df3638d70ffdILE2IwmdRUKWyz | merged 2026-11-24 13:00 (history first mount 246→18 ms; flaky tests fixed; 05K links) | 0c477af |

**PR #13 opened 2026-11-25** (https://github.com/Enderjado/Thesis-App/pull/13).

## Owner review fixes (2026-11-25, `docs/plan/05-owner-review-fixes.md`)
Owner keyboard: ABC-QWERTZ. Decisions: Shortcuts sheet = ⌥⌘K + listed in ⌘K; Perf HUD → ⌃⌥⌘P.
| Slice | Branch | Worktree | Port | Session | State |
|---|---|---|---|---|---|
| keys | 05/keys | ~/conductor/workspaces/thesis-app/05-keys | 1523 | ses_df0261256ffeQLPE1G6yo4TtRA | merged 01:05 (⌥⌘K, ⌘K entry, QWERTZ character matching, HUD ⌃⌥⌘P) |
| pinch | 05/pinch | ~/conductor/workspaces/thesis-app/05-pinch | 1524 | ses_df026129effeuekkMW7JkYqJ0Z | merged 01:15 (GPU-only pinch; reader tile requests per step 22–46 → 0; drops 56 → 3) |
| back-nav | 05/back-nav | ~/conductor/workspaces/thesis-app/05-back-nav | 1525 | ses_df026146bffeBzO0uzctO0cuNZ | merged 00:58 (stores per project; back paints cached data in one frame) |

## Known gaps / follow-ups
- 2026-11-24: OpenCode Go upstream errors (502/timeouts/ECONNRESET) killed both review workers ~15:57; workers restarted by sup.py died when sup hit the 2 h tool limit at 18:17 → sup.py now double-forks.
- Integrate list (orchestrator review of 03A): `@` popup is see-through (editor text shows behind it) and its group
  order differs from 03A (app: "From your library" first); shared demo seed differs from artboards (31 pp / 1,382
  words vs 42 pp / 3,412; chapter text longer); Sidebar `contextualSection` hides outline on 04A (area-write note);
  06A artboard still draws pre-2b file tabs. 02C DSSIM 0.91 and 02A 0.47→0.59 (worse) need a look; 01D snapshot hangs;
  per-state deep links (01S-*, 07S-*) not in artboards.tsv.
- bench (dev build): ⌘K UI p95 28 ms (6 IPC calls per key, area-shell); key→editor paint p50 9 / p95 18 ms (budget 8, area-write); key→preview p50 59 / p95 82 ✓; memory soak web 245→977 MB (reader +700 MB on 50 open/close, area-research; release re-measure); history first mount 226 ms jump (area-history); reading tracker 1 s interval (area-research); engine 82→349 MB (perf-core).
- Wave 2 notes: snapshots lack the native traffic lights (Paper draws them) → global mask needed; many DSSIM fails are demo-data drift (01A sort/rows/drop zone) → align `tw-demo` with the artboards; axe color-contrast on `--c-text-4` meta ≥ 11 px is an accepted exception.
- 2026-11-24: resume messages for bench/perf-core never arrived (relative path in launch.sh) → fixed in launch.sh, both relaunched 01:05.
- CI on main fails at 0 steps since Issue 3 (Actions minutes on a private repo); owner makes the repo public.
