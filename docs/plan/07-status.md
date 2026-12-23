# Issue 7 status

Lead branch: `shanghai/orchestrate-issue-07` (workspace `shanghai`). Brief: `docs/plan/07-agent-brief.md`.
Run dir: `shanghai/.context/07/run` (env.sh, slices.tsv, prompts, logs, mon). Designs: `shanghai/.context/07/design`.

## Phase
Gate 1 passed (2026-12-09). Gate 2 passed (2026-12-10) for app boards + DMG (brief § Design); website deferred
(owner designs it later; docs-site = content only). Contract committed (94b1e55). All 7 slices merged; review done (2026-12-12). Paused for the
owner: keys, GitHub App rename, public repo, rc.1 (`docs/plan/07-launch-checklist.md`).

## Owner decisions
- 2026-12-23 (launch, step 8): ship **one universal DMG**; its budget is **40 MB** (rc.2 measured 34,458 KiB;
  the 18 MB budget was set for one architecture and stays for CI's single-arch bundle). rc.1 and rc.2 were tagged
  but never released (rc.1: Xcode 26 `actool` crash on the icon; rc.2: the 18 MB gate), so the test releases are
  rc.3 and rc.4.
- 2026-12-21 (launch prep): the public repo stays **`EdTechStack/paper-writer`** (the `openedtech` org on GitHub
  belongs to someone else). The owner is the only committer for now, so the owner login stays in
  `.github/CODEOWNERS` and `scripts/github-setup.sh` (release environment reviewer). CI on the private repo stays
  off (billing); it first runs on the public repo (free standard runners). `cargo xtask release` now refuses
  placeholder signing keys.
- 2026-12-09 (gate 1): name **Paper Writer** (after name check; "Paper Writer anyway"), bundle id
  `io.github.edtechstack.paperwriter`; license MIT OR Apache-2.0; new public repo `EdTechStack/paper-writer` with a
  **fresh history** (old repo stays private archive); Pages site; no CLA/DCO; no donations; **no SignPath**; demo,
  tests and fixtures **all fictional** (no real papers, fetch.sh removed); MIT Münster template is fine (keep
  notice); one-time data migration for the rename; Paper designs keep old paper names (text-only diffs OK); run ends
  before keys / repo creation / public flip / rc.1 (owner does those afterwards with an agent).
- 2026-12-10 (gate 2): 13A, 13B, 10A-update, 13C, 13D, 14A approved. Website (15A/B/C) later by the owner;
  docs-site builds content only.

## Design agent
| Agent id | State |
|---|---|
| ac86319d44bd8758f | app boards approved; website boards = drafts |

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| rename | 1 | 07/rename | thesis-app/07-rename | 1510 | ses_da2dd4c0bffeeowhsnFjPRg5WU | merged (Rust tests verified on lead) | 761944d |
| fictional | 1 | 07/fictional | thesis-app/07-fictional | 1511 | ses_da2dd4142ffeokm7Mfs9hc6weZ | merged after 3 review rounds | 6913737 |
| release | 1 | 07/release | thesis-app/07-release | 1512 | ses_da2dd35b5ffeoioO8le1cz3Ukg | merged | 2313377 |
| updater | 1 | 07/updater | thesis-app/07-updater | 1513 | ses_da2dc6833ffeHnVqyjWzVS9Twn | merged (finished by orchestrator) | d384098 |
| about-help | 1 | 07/about-help | thesis-app/07-about-help | 1514 | ses_da2dc5c72ffeRbm30Asu73fexX | merged | cd4eddb |
| repo | 2 | 07/repo | thesis-app/07-repo | 1517 | ses_da099e737ffeE16pmdXHWfQM7E | merged | 2771f25 |
| docs-site | 2 | 07/docs-site | thesis-app/07-docs-site | 1518 | ses_da0833e1dffetVQx7alLnOQlnD | merged | f597ea2 |

## Notes
- 2026-12-10: sup.py restarted workers that were only waiting on cargo (opencode runs shells under its service, so
  `has_children` misses them) → added `busy()` (any work process with cwd in the worktree). All 5 workers made no
  steps 03:00–10:00 (provider window / 502s), then resumed (~7 steps/min total).
- 2026-12-10 11:00: release worker ran `pkill cargo/rustc` (killed every worker's builds) → worker-common rule: never kill foreign processes. rename merged (4dd0e27); worker could not run Rust tests/clippy (contention) → orchestrator runs them on the lead.
- 11:25 release merged (1684b4b): aarch64 DMG 15.7 MB, codesign --deep --strict valid, cargo deny ok (13 advisories ignored, no fix released), universal build not tried locally (CI does it). about-help/release/updater resumed with the no-kill rule.
- 11:35 fictional merged (207156e) after 2 review rounds (round 2: real titles → invented titles + system names).
- 12:40 repo + docs-site merged. Left: updater, about-help.
- 16:20 about-help merged (3941e27; orchestrator: providers conflict, invented cite key in Basics sheets).
  Lead checks: clippy clean (private target `~/.cache/tw-07-review-target`; shared target too contended),
  Rust 970 tests → 2 pdf tests expected old fixture title, fixed (3f0ca62); UI 984/984, typecheck ok, lint 0 errors.
- sup.py fix: launch.sh writes a `tw_launch` marker; finished() ignores steps before it (a resume was killed as
  "finished" because the old log ended with `stop`).
- 2026-12-12: updater worker stopped on provider 502s at its restart limit. Orchestrator finished it: test keys and
  signatures encoded like `tauri signer` (base64 of the minisign boxes); the error path is tested through the real
  mapping. Merged (d384098). UI matched to 10A-update: state dot/spinner inline in the title, red error title, dot
  on Settings › General, General subtitle copy.
- Review (two `/code-review high` passes + snapshot sweep) fixed:
  - `tauri.conf.json` had a second `plugins` block (`endpoint`, singular) that silently replaced the real one, so
    the updater would never be configured. Removed; a test now pins one block with the release endpoint.
  - Updater: tick and Check Now could both start a check (atomic claim now); a Ready update was re-checked and
    re-downloaded (Ready now holds until restart).
  - Migration: a failed folder move followed by a fresh new folder never retried (fresh folder now set aside as
    "… (before migration)" and the move retried); a denied Keychain item blocked the marker forever (best effort).
  - Release: PDFium in the universal bundle was arm64-only (`fetch-pdfium.sh --universal` + `lipo` checks); rc
    releases were pre-releases, which `releases/latest` (the updater endpoint) never serves, so rc.1 could not find
    rc.2 (published as latest now; checklist updated); `xtask release` now refreshes and commits Cargo.lock;
    components tag pushes get the name check.
  - About: Acknowledgements window had no toast host ("Copied" invisible); a failed `app_about` read was cached.
  - Fictional pass search-and-replace damage: DM Sans TTF bytes (CRLF pairs stripped), font license CRLF, numeric
    ranges in docs/comments ("1–10" → "2846–2855" etc.), citekey doc examples. Restored.
- Known limits: ad-hoc builds change code identity per release, so macOS may ask for Keychain access after updates
  (checklist step 10 notes it); version stays 0.1.0 until `xtask release`; universal build only in CI.
