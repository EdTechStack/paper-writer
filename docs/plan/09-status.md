# Issue 9 status

Lead branch: `richmond/issue-9-orchestration` (workspace `richmond`), pushed as `09/lead`. Based on `08/lead` `67a156a`.
Brief: `09-agent-brief.md`. Run dir: `richmond/.context/09/run`. Designs: `richmond/.context/09/design`.

## Phase
Gate 1 passed (2026-12-24): owner said "go" to all recommendations. Next: wave 1 and the boards (gate 2: owner approves).

## Owner decisions
See the brief. Finish line: reviewed build + CI packages; no release, no tag, no merge to `main`.

## To pull in later
- Mac fixes that the Issue 8 chat prepares for `main` (`08-status.md`, "Fixes that Mac 0.9.0 needs too").
- `fix/keychain-prompts` (workspace `kyoto`): GitHub sign-in and the Keychain.
Both arrive through `main` → `08/lead`; merge `08/lead` again before the review.

## Design agent
| Agent id | State |
|---|---|

## Slices
| Slice | Wave | Port | Session | State |
|---|---|---|---|---|
| build | 1 | 1531 | | |
| services | 1 | 1532 | | |
| engines | 1 | 1533 | | |
| webview | 1 | 1534 | | |
| frame | 2 | 1535 | | waits for boards |
| packages | 2 | 1536 | | |
| integrate | 3 | 1537 | | |
