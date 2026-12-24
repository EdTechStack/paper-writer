# Issue 8 status

Lead branch: `madrid/issue-8-orchestration` (workspace `madrid`), pushed as `08/lead`. Brief: `08-agent-brief.md`.
Run dir: `madrid/.context/08/run`. Designs: `madrid/.context/08/design`.

## Phase
Gate 1 passed (2026-12-23): owner accepted the split and all recommendations and asked for an autonomous run with no
further questions; review in the morning. Gate 2 is provisional (orchestrator approves, owner reviews later).
Orchestrator runs on Opus 5.6 (owner OK).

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

## Notes
- 2026-12-23: Mac was on battery at 10 % when the run started. If it stopped, resume from here.
- 2026-12-24 00:20: the OpenCode Go subscription has ended (403). Workers run on the free variant of the same model
  (`opencode/deepseek-v4.1-flash-free#high`) through a run-local copy of the skill: `madrid/.context/08/skill`. Use its
  `launch.sh` / `sup.py`, not the global ones. No paid API key is used.
