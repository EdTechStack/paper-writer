# Issue 14 status

Lead branch: `bangalore/issue-14-orchestration` (workspace `bangalore`). Plan: `docs/plan/14-browser-import.md`.
Throwaway test code: `.context/14/spike` (automated), `.context/14/try` (for the owner; `start.command` opens a separate Chrome).

## Phase
Gate 1 passed (owner "go", 2026-12-27). Boards 21A to 21H are drawn and shown to the owner; gate 2 passed 2026-12-28: all boards approved, "BibTeX" instead of "Entry", white icon. Wave 1 runs at the same time (owner agreed).
Contract: `6df32f3`. All four of wave 1 were started. Boards: node ids in the brief.
Run dir: `.context/14/run`. Targets: `.context/tmp/target-<slice>` (one per slice). The owner has not said whether the ScienceDirect PDF joined by itself in version 2 of the test extension.

| Slice | Wave | Port | State | Branch |
|---|---|---|---|---|
| helper | 1 | 1550 | **merged** (reviewed twice, `ses_d476fb5d3ffe38v8t6yw1uCQXj`) | `14/helper` |
| intake | 1 | 1551 | **merged** (`ses_d476fa5c9ffeJi63MQ1wly1uOJ`) | `14/intake` |
| connect | 1 | 1552 | **merged** (`ses_d474b6714ffenFmsn7nE4fEOTr`) | `14/connect` |
| reader | 1 | 1553 | **merged** (reviewed three times, `ses_d476fd1d9ffeKQs8AooNNU3pfZ`) | `14/reader` |
| panel | 2 | 1554 | **merged** 2026-12-28, small fixes by the lead | `14/panel` |
| app-ui | 2 | 1555 | **merged** 2026-12-28, small fixes by the lead | `14/app-ui` |
| packing | 2 | 1556 | **merged** 2026-12-28, CI green on Windows and Linux | `14/packing` |

All slices and the fixes from `/code-review high` (18 findings, all handled) are joined (2026-12-28). Pushed on 2026-12-29 (owner: yes); the same commit as `14/joined` runs the Windows, Linux and package checks.
Checked on the joined code: clippy, 1213 Rust tests (on 2026-12-29 `device_flow` of the `github` crate failed once beside other work and passed in the next full run), 1082 UI tests, 210 extension tests plus its browser run (8 steps), 192 site tests, `test-packaging.sh`.
The whole chain ran with real parts in a demo world: `.context/14/spike/full.mjs` (Chrome) and `search_full.py` (hidden Search copy).
Release app for the owner: `~/Paper Writer Test/Paper Writer.app` (delete it after the test too). `hello` 12 to 26 ms (limit 300 ms); `snap --bundled` 21C, 21D, 21E, 21F without errors.
**Owner's test, 2026-12-29:** Chrome good. Fixed since: Search could not connect (it reads Chrome's registration first, and gives a copy in Downloads its own id: all
registrations now let every Search id in, `ids::ids_in_search`); a title alone was called BibTeX (`entry_present`); rows lay on top of each other after the first
papers (`PaperList`, one element per paper); the 16 and 32 px icons are the logo's own shape (`cargo xtask icons`). `search_owner.py` repeats the owner's Search case.
The owner's own Search connected on 2026-12-29 with these fixes.
**Merged with `main` on 2026-12-30** (Issues 11, 12, 13; nine files, both sides kept). The browser section now stands at the top of Issue 13's page
"Citations & library". Checked after the merge: clippy, 1516 Rust, 1622 UI, 212 extension, 192 site tests, `full.mjs` (Chrome) and `search_owner.py` (Search).
**Pull request:** #43, opened 2026-12-30. Windows, Linux and all other checks were green there; two LaTeX log tests of Issue 12 got a path that is full on Windows too,
and the Mac job was stopped at its 45 minutes with every test passed (no cache was left, and `main`'s own nightly was stopped the same way), so its limit is now 90.
**Merged** on 2026-12-30 (`bd9c46a5`), ships in v0.11.0. Linux limits since then (owner): AppImage 110 MB, deb and rpm 30 MB; the packages had 101.5, 25.2 and 25.9 MB.
**Open:** Windows: does "Show in Paper Writer" bring the window to the front; Edge by hand; B2 and B3 (another chat).
**Released** in v0.11.0 on 2026-12-30, with Issues 11, 12 and 13 and the engine from `components-2026.12.6`. `ROADMAP.md` and the site's counts are updated. The Mac DMG has 39.1 of its 40 MB.
AppImage: 86 KiB over its 100 MB limit on 2026-12-29 (run 52551731874, everything else green); zstd level 22 instead of 19 saved only 4 KiB.
Known failures without our code (lead branch before `intake`, 2026-12-27): `diff::reexports_a_missing_milestone_pdf_from_its_version` (label
`ballard2020twotower`), `export::export_pdf_pdfa_and_zip_end_to_end` (`Thesis.pdf` instead of `Thesis_v24.pdf`), `diff::rendered_latex_diff_of_the_seminar_paper` (only
the time limit of the cache, on a busy Mac). Not part of this issue: tell the owner at the end.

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
