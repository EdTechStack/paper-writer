# Issue 14 status

Lead branch: `bangalore/issue-14-orchestration` (workspace `bangalore`). Plan: `docs/plan/14-browser-import.md`.
Throwaway test code: `.context/14/spike` (automated), `.context/14/try` (for the owner; `start.command` opens a separate Chrome).

## Phase
Gate 1 passed (owner "go", 2026-12-27). Boards 21A to 21H are drawn and shown to the owner; gate 2 passed 2026-12-28: all boards approved, "BibTeX" instead of "Entry", white icon. Wave 1 runs at the same time (owner agreed).
Contract: `6df32f3`. All four of wave 1 were started. Boards: node ids in the brief.
Run dir: `.context/14/run`. Targets: `.context/tmp/target-<slice>` (one per slice). The owner has not reported on version 2 of the test extension yet.

| Slice | Wave | Port | State | Branch |
|---|---|---|---|---|
| helper | 1 | 1550 | **merged** (reviewed twice, `ses_d476fb5d3ffe38v8t6yw1uCQXj`) | `14/helper` |
| intake | 1 | 1551 | **merged** (`ses_d476fa5c9ffeJi63MQ1wly1uOJ`) | `14/intake` |
| connect | 1 | 1552 | **merged** (`ses_d474b6714ffenFmsn7nE4fEOTr`) | `14/connect` |
| reader | 1 | 1553 | **merged** (reviewed three times, `ses_d476fd1d9ffeKQs8AooNNU3pfZ`) | `14/reader` |
| panel | 2 | 1554 | running, `ses_d430ddd34ffeq4wE37jhYhJ3Lg` | `14/panel` |
| app-ui | 2 | 1555 | worktree and prompt ready, starts with the charger | `14/app-ui` |
| packing | 2 | 1556 | worktree and prompt ready, starts with the charger | `14/packing` |

**Paused 2026-12-28 02:25 (battery empty), resumed 14:47 with `prompts/resume.md`.** `intake` (round 2) and `connect` (round 1) were stopped in the middle; their work is a WIP commit on
their branches, checks not run. With the charger: resume both sessions (`launch.sh <run> <slice> <session> <msg>`: "go on where you stopped, your changes are in
the WIP commit"), then `sup.py`. The computer slept in short pieces from 23:46 on, so the 2 hours before brought little.
GitHub was not reachable on 2026-12-27; it is again since 2026-12-28 14:46. Pushed: `14/helper`, `14/reader`. The lead branch is not pushed (ask first).
Known failures without our code (lead branch before `intake`, 2026-12-27): `diff::reexports_a_missing_milestone_pdf_from_its_version` (label
`ballard2020twotower`), `export::export_pdf_pdfa_and_zip_end_to_end` (`Thesis.pdf` instead of `Thesis_v24.pdf`), `diff::rendered_latex_diff_of_the_seminar_paper` (only
the time limit of the cache, on a busy Mac). Not part of this issue: tell the owner at the end.
Check at the end: helper `hello` under 300 ms in a release build; Windows: does "Show in Paper Writer" bring the window to the front?

Outside the repo, delete after the test: `~/Paper Writer Test/`, `~/Library/Application Support/Chromium/NativeMessagingHosts/com.paperwriter.test.json`.
Tests: `.context/14/spike/scenario.mjs follow|join` (Chrome), `search_probe.py <Search checkout>` (Search, hidden copy). Safari project: `.context/14/safari`.

## Owner decisions (2026-12-26)
- Setup test: only the owner tries the rough version before design. More people test before the release.
- Browsers: Chrome and Edge promised (Search must work too, see 2026-12-27).
- B2 (PDF for a known paper is thrown away) and B3 (LaTeX projects missing in Add Paper): fixed by another chat. Wait for that merge
  and build on it. On 2026-12-26 both were still in `main` and no pull request was open.
- App closed: keep the paper, add it at the next start (W7).
- Not confirmed yet: W5 (our own lookup before the publisher's BibTeX).
- 2026-12-27: the panel follows the page by itself. An opened PDF joins its paper by itself. It must also run in Search. The owner wants a
  Safari version.
- 2026-12-27: access to all websites: yes. Safari: not now. BibTeX: our own lookup first, pasted BibTeX as it is. B2 and B3 are not part of
  this issue: another chat does them, take them in from `main`.
