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
| Slice | Wave | Port | Session | State | Last sha |
|---|---|---|---|---|---|
| build | 1 | 1510 | ses_d5add983fffe7P62aLST6JnBKM | running | |
| keyboard | 1 | 1511 | ses_d5add874fffey4CoJu4oC1tCvA | running | |
| webview | 1 | 1512 | ses_d5add7771ffe6Ikf7cw0BInwkA | running | |
| files | 2 | 1513 | | planned | |
| services | 2 | 1514 | | planned | |
| engines | 2 | 1515 | | planned | |
| frame | 1 (moved up) | 1516 | ses_d5ad55798ffeuqL4jWZqoRjroh | running | |
| installer | 3 | 1517 | | planned | |
| integrate | 4 | 1518 | | planned | |

## Notes
- 2026-12-23: Mac was on battery at 10 % when the run started. If it stopped, resume from here.
- 2026-12-24 00:20: the OpenCode Go subscription has ended (403). Workers run on the free variant of the same model
  (`opencode/deepseek-v4.1-flash-free#high`) through a run-local copy of the skill: `madrid/.context/08/skill`. Use its
  `launch.sh` / `sup.py`, not the global ones. No paid API key is used.
