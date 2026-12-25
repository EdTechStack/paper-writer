# Issue 8 status

Lead branch: `madrid/issue-8-orchestration` (workspace `madrid`), pushed as `08/lead`. Brief: `08-agent-brief.md`.
Run dir: `madrid/.context/08/run`. Designs: `madrid/.context/08/design`.

## Phase
Gate 1 passed (2026-12-23): owner accepted the split and all recommendations and asked for an autonomous run with no
further questions; review in the morning. Gate 2 is provisional (orchestrator approves, owner reviews later).
Orchestrator runs on Opus 5.6 (owner OK).
Review done 2026-12-24. Mac 0.9.0 shipped on 2026-12-25 and is merged in; the owner asked for the pull request.
**Next: merge the pull request (before Issue 9, which builds on this branch), then `08-launch-checklist.md`.**

## Owner decisions
See the brief. Finish line: reviewed build + CI installer; no release, no tag, no merge to `main`.

## Design agent
| Agent id | State |
|---|---|
| a4485ee47f934447a | 16A–16G done, provisionally approved 2026-12-24 |

## Slices
All merged into the lead branch. The workers' free quota ended on 2026-12-24 about 00:30; from then on the orchestrator
built the slices itself.

| Slice | State |
|---|---|
| build (CI, PDFium, snapshots on Windows) | done |
| keyboard (one formatter, AltGr-safe shortcuts) | done |
| webview (asset URLs, scrollbars, zoom, context menu) | done |
| files (line ends, names, long paths, locked files) | done |
| services (app data, clipboard, icon, Zotero, one instance) | done |
| engines (Typst engine, TeX Live on Windows) | done |
| frame (title bar, app menu, Snap Layouts) | done |
| installer (NSIS, updater, release workflow, docs) | done; a release was never run (finish line) |
| integrate | done, see "Checks" |

## Checks
Windows runs on GitHub (Windows Server 2025 x64, Windows 11 ARM), all on `08/lead`, before Mac 0.9.0 was merged in. The
numbers after that are in the pull request.

| Check | Result |
|---|---|
| Windows x64: clippy, tests, 50 kill rounds | 1007 of 1007 (run 51494305293) |
| Windows ARM: clippy, tests, 50 kill rounds | 1007 of 1007 (run 51490359989) |
| TeX on Windows x64 and ARM: install, compile, biber, marked changes | pass |
| App smoke on x64 and ARM | pass; keystroke to preview p50 32 ms / 42 ms in a debug build |
| Pictures of every deep link | x64 76 of 76, ARM 76 of 76 |
| Installer | 13 MB; silent install, update over it and uninstall pass; project and settings are kept |
| The installed app on a real desktop (`scripts/test-window.ps1`) | Snap Layouts, maximize, restore, drag, app menu, minimize, close pass |
| Start of the installed app | first ever 11.6 s (makes the demo world and WebView2's first profile); after that first paint 0.7 s, usable 1.2 s |
| Mac: Rust | 1016 passed, 3 failed (below); clippy clean, also for the Windows target |
| Mac: UI | 1020 passed, `tsc` and `eslint` without errors |
| Mac: pictures | 76 of 76, also with the UI inside the app |

Known failures, all three also on `main`:
- `every_curated_pdftex_font_compiles`: the TeX pack has no `cm-super` (owner decision, about 60 MB).
- `export_pdf_pdfa_and_zip_end_to_end` expects the old file name; `reexports_a_missing_milestone_pdf_from_its_version`:
  the demo's v22 cites a key that is not in its `refs.bib`. Both run only with `TW_ENGINE_BIN` set.

Seen once, not explained for sure: in run 51494305293 the picture of `00G` (All Papers) was taken after the 8 s limit with
no papers in it. 40 more starts on Windows were all fine (1.1 to 2.3 s, run 51499834047). The first index of the papers
waits for SQLite to flush to disk (0.15 to 1.1 s in those runs), so a stalled disk is the likely cause. The list shows
nothing at all while it waits.

Never run: a release (`release-app.yml` is only linted), the auto-update, a real PC with a person at it.

## Merge with Mac 0.9.0
- The Mac fixes found here (release CSP, reduced motion, first build, `settled`, folder names in LaTeX, TeX pack) shipped
  in 0.9.0. The branch keeps its own version of those files.
- Sign-ins: `tw_core::keychain` is the one place for secrets. On the Mac it is Apple's `security` tool as in 0.9.0, on
  Windows the Credential Manager. Same names and checks on both.

## Notes
- 2026-12-23: Mac was on battery at 10 % when the run started. If it stopped, resume from here.
- 2026-12-24 00:20: the OpenCode Go subscription has ended (403). Workers run on the free variant of the same model
  (`opencode/deepseek-v4.1-flash-free#high`) through a run-local copy of the skill: `madrid/.context/08/skill`. Use its
  `launch.sh` / `sup.py`, not the global ones. No paid API key is used.
