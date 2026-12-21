# Issue 5b status

Lead branch: `managua/issue-5b-orchestration` (workspace `managua`). Brief: `docs/plan/05b-agent-brief.md`.
Run dir: `managua/.context/05b/run` (env.sh, slices.tsv, prompts, logs, mon). Rest-state baselines: `managua/.context/05b/baseline`.

## Phase
Done (2026-12-05): owner approved the app after gate-3 rounds 1–13 ("everything works perfectly"); PR opened and merged.
UI: typecheck 0 errors, lint 0 errors, vitest 890/890. No Rust changes.

## Owner decisions
- 2026-12-03: scope = every catalogue row A1–D6 (A3/A10 may be dropped at gate 2).
- 2026-12-03: wave 1 = 3 parallel slices on stub contracts; no Paper (Motion Lab = gate 2).
- 2026-12-03: perf budgets = report + fix clear misses; rest-state check = side-by-side review, DSSIM as hint.
- 2026-12-03: plan approved ("Go").
- 2026-12-05 (gate 3, round 13): leaving Select, the checkboxes vanish at once (no animation); only the title glides back.
- 2026-12-05 (gate 3, round 12): missing-PDF icon removed; leaving Select the lane slides left in lockstep with the title (same distance, same spring) — measured in the app, no overlap.
- 2026-12-05 (gate 3, round 11): missing-PDF badge centred in Read + Cited in; Select mode keeps the Library subtitle and the Download missing PDFs button; select lane fades out fast on leave (no overlap with the title).
- 2026-12-05 (gate 3, round 10): missing-PDF badge spans Read + Cited in, flush right (Year stays in its column); Select lane via shared `toggleLane` (FLIP: only moved cells glide, right columns fixed; bouncy spring) in Library and Citations.
- 2026-12-04 (gate 3, round 9): Library + Citations toolbar order Filter & sort → Select → search; Library Select mode drops the count row and slides a checkbox lane in/out like Citations; setInstant now writes values synchronously (fixes the Citations select-leave jerk and every set-then-relayout).
- 2026-12-04 (gate 3, round 8): zoom spring only ran on the first click (separate instant jump not taken as the start) → one animation with explicit from → to; subtitle line reserved while it loads (title no longer jumps up).
- 2026-12-04 (gate 3, round 7): subtitles also type out for Document Settings, History, Projects home tabs (replay per route); zoom from controls springs with a small bounce (spring.zoom) in Reader / Paper pane / Preview; the zoom % is a field (type a value, ↩).
- 2026-12-04 (gate 3, round 6): owner idea: header subtitles type out once their data is known (TypeOut); toolbar title A4 cross-fade dropped (instant).
- 2026-12-04 (gate 3, round 5): sidebar pill snapped instead of sliding to Manuscript / Document Settings (nav resize re-placed it) → resize only re-places when the target moved; Document Settings header title aligned to the 20 px toolbar inset.
- 2026-12-04 (gate 3, round 4): Notes and Document Settings (own toolbar band) had a visible rise → views that hide the shell toolbar get no slide; the toolbar band never moves.
- 2026-12-04 (gate 3, round 3): first open of a tab felt slow with the fade-in → tabs show at full opacity at once, only a small snappy rise/slide; toolbar title switches instantly.
- 2026-12-04 (gate 3, round 2): tab switches showed the old tab's text over Notes/Manuscript and Document Settings 'bounced' (toolbar hides → ghost jumped): route views + toolbar titles now swap without a ghost (quick fade + rise). Sidebar close also bounces (`--sb-w` overshoot).
- 2026-12-04 (gate 3, owner in the app): fix blank tab on first open; toggle icons must not flicker (no glyph twins, no press scale in toggle groups); Focus is exclusive (only Focus selected while on); sidebar open = width + slide together with a slight bounce (`spring.sidebar`).
- 2026-12-04 (gate 2): A1 area switch looked flickery → Swap is now a true cross-dissolve (new view opaque under the fading ghost). All other rows approved implicitly: owner said continue with everything, no more questions; reviews the final app in the morning.

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| prims-view | 1 | 05b/prims-view | thesis-app/05b-prims-view | 1510 | ses_dc218f3ccffd36l6ihy9VhHfeJ | merged | 60144e2 |
| prims-list | 1 | 05b/prims-list | thesis-app/05b-prims-list | 1511 | ses_dc218f3ccffeHyFyz7H6o4RwC3 | merged | 202b496 |
| lab | 1 | 05b/lab | thesis-app/05b-lab | 1512 | ses_dc218f3cdffe9TnQPq0Pb3RBgo | merged | a2e72b8 |
| shell | 2 | 05b/shell | thesis-app/05b-shell | 1513 | ses_dc136000bffeyksqgcMVSXd9Dz | merged | bf657e7 |
| lists | 2 | 05b/lists | thesis-app/05b-lists | 1514 | ses_dc136000bffdqQmoFqGBhYEx0E | merged | 065e6ce |
| research | 2 | 05b/research | thesis-app/05b-research | 1515 | ses_dc13600e5ffeLxYXOlXbxp0qLc | merged | 2e7f435 |
| write | 2 | 05b/write | thesis-app/05b-write | 1516 | ses_dc13600e6ffeRVVrQNpAe2IV3v | merged | 17bb531 |
| verify | 2 | 05b/verify | thesis-app/05b-verify | 1517 | ses_dc13600e6ffdVR9BfMGL1VtlRQ | merged | 1cfc253 |
