# Issue 14 status

Lead branch: `bangalore/issue-14-orchestration` (workspace `bangalore`). Plan: `docs/plan/14-browser-import.md`.
Throwaway test code: `.context/14/spike` (automated), `.context/14/try` (for the owner; `start.command` opens a separate Chrome).

## Phase
Gate 1, Step 0 (prove it first). Technical part done on macOS, results in the plan §1. Waiting for the owner's own try. No design, no slices yet.

## Owner decisions (2026-12-26)
- Setup test: only the owner tries the rough version before design. More people test before the release.
- Browsers: Chrome and Edge only.
- B2 (PDF for a known paper is thrown away) and B3 (LaTeX projects missing in Add Paper): fixed by another chat. Wait for that merge
  and build on it. On 2026-12-26 both were still in `main` and no pull request was open.
- App closed: keep the paper, add it at the next start (W7).
- Not confirmed yet: W5 (our own lookup before the publisher's BibTeX).
