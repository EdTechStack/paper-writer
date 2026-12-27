# Issue 14 status

Lead branch: `bangalore/issue-14-orchestration` (workspace `bangalore`). Plan: `docs/plan/14-browser-import.md`.
Throwaway test code: `.context/14/spike` (automated), `.context/14/try` (for the owner; `start.command` opens a separate Chrome).

## Phase
Gate 1, Step 0 (prove it first). The owner tried version 1 (2026-12-26/27); version 2 answers the findings (plan §1). Waiting for the owner's try of
version 2 in Chrome, Search and Safari. No design, no slices yet.

Outside the repo, delete after the test: `~/Paper Writer Test/`, `~/Library/Application Support/Chromium/NativeMessagingHosts/com.paperwriter.test.json`.
Tests: `.context/14/spike/scenario.mjs follow|join` (Chrome), `search_probe.py <Search checkout>` (Search, hidden copy). Safari project: `.context/14/safari`.

## Owner decisions (2026-12-26)
- Setup test: only the owner tries the rough version before design. More people test before the release.
- Browsers: Chrome and Edge only.
- B2 (PDF for a known paper is thrown away) and B3 (LaTeX projects missing in Add Paper): fixed by another chat. Wait for that merge
  and build on it. On 2026-12-26 both were still in `main` and no pull request was open.
- App closed: keep the paper, add it at the next start (W7).
- Not confirmed yet: W5 (our own lookup before the publisher's BibTeX).
- 2026-12-27: the panel follows the page by itself. An opened PDF joins its paper by itself. It must also run in Search. The owner wants a
  Safari version.
- 2026-12-27: access to all websites: yes. Safari: not now. BibTeX: our own lookup first, pasted BibTeX as it is. B2 and B3 are not part of
  this issue: another chat does them, take them in from `main`.
