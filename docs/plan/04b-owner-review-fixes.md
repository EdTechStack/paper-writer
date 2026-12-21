# Issue 4b: owner review fixes (after testing PR #9)

The owner tested Issue 4 in the demo app on 2026-11-21. This batch fixes what they found. It builds on the Issue 4
branch (`pangyo/issue-4-implement`, PR #9); the lead branch for 4b is `issue-4b/lead`.

Rules: read `CLAUDE.md` first (build/run/verify, layout, UI plumbing) and `docs/plan/00-overview.md` §5–§9. Plain
language in the UI. Fix root causes in the layer that owns the behaviour; no demo-only special cases. Every fix gets a
regression test (Rust or vitest) where it can be tested. Design changes go to Paper first and wait for owner approval
(only the History items need that).

## Findings (owner's words, then what we do)

### Writing (slice `write`)
1. "The cursor should become the text cursor when hovering over Typst text." → I-beam cursor over all selectable
   text: the CodeMirror editor content and the live preview's selectable text layer (Issue 2b). Keep the arrow on
   chrome, gutters and page margins.
2. "Something wrong with creating new chapters: when renaming one it can not find it and also cannot delete it." →
   Reproduce: New chapter → rename it → it can't be found (outline/Folder pane/open) and can't be deleted. Fix the
   root cause (likely the chapter's path/id isn't updated in every place after rename: `thesis.toml` chapter list,
   outline, open write session/buffers, watcher, Folder pane, history paths). Rename and delete must work right after
   create, after reopening the project, and with unsaved edits.

### Reader (slice `reader`)
3. "When reading a paper sometimes it freezes and is not loading; even after reopening the paper it still has the same
   problem (paper Tessera)." → Reproduce with the demo paper Tessera (`corrigan2024segmentlevel`). Find why rendering stalls
   and why it persists across reopen (poisoned tile/page cache, stuck PDFium job, a page that errors and blocks the
   queue, …). Fix so every page renders; a failing page must never block others or persist.
4. "When reading a paper you cannot zoom with scrolling." → Pinch-to-zoom on the trackpad and ⌘/Ctrl + scroll wheel zoom
   around the pointer, with the existing zoom limits/steps (Issue 3b) and smooth tile re-rendering.
5. "When marking text and you move the mouse slightly underneath the text, instead of marking up to that point it marks
   the text on top of the selection." → Dragging below/between lines must extend the selection to the nearest text
   position in reading order (like Preview.app), never jump backwards to text above.

### Notes (slice `notes`)
6. "In the paper notes before you had the ability to write text in the summary and questions, but now you cannot
   anymore. You can only change the title and set the relevance." → Regression. Summary and Questions (and any other
   paper-note body sections) must be editable again, autosave, and round-trip to the note file. Find which change
   broke it (Issue 3b/4 history) and add a test.

### History (slice `history`, design first)
7. "In the history the notes section is not saving anything it seems; it stays completely blank. I want there also to
   see directly which note changed how, to be able to switch between." → The Notes filter must list every change to
   notes (edits are committed by autosave/versions). Its compare pane shows the changed notes (switchable list) and,
   for the selected note, its text diff (added green / removed red, rendered markdown or source).
8. "For the history of the papers, changes appear like 'annotated 2 papers'. But other stuff like thesis writing
   changes also appear. It should only show paper annotation, margin notes and adding and removing papers. The
   differences should also be shown there so you can review the changes in different papers." → The Papers filter
   lists only library changes (highlights, margin notes, papers added/removed). Its compare pane shows the changed
   papers (switchable) and, per paper, the added/removed/edited highlights and margin notes (quote, color, page,
   note text) and added/removed papers.
9. "In the history the thesis shows versions, whereas papers shows timestamps. Keep the versions for all of them. If
   the timestamps are autosaves, change them to versions like 21.3." → Every History row carries a version label:
   saved versions `v21`; everything after a version and before the next one (autosaves, library and import
   changes) is numbered `v21.1`, `v21.2`, … in time order. Same numbering in all filters, compare chips, restore sheet
   and toasts. Derived from history order (no new commit trailers needed for old commits).

Paper (**approved by the owner 2026-11-21**): 05A History `JHK-0` (sub-version labels), 05F History — Notes `1AVI-0`,
05G History — Papers `1BBA-0` (Changes view; added/removed papers are their own tabs), 05H History — Papers · Paper view
`1BYN-0` (Changes | Paper toggle; the highlighted paper with NEW/EDITED/REMOVED highlight marks). Owner decisions: added/
removed papers as tabs; no Rendered/Source toggle for Papers (Changes | Paper instead); the new demo events may be seeded.

Demo history sequence to seed (Europe/Berlin; ★ = new event):
v19 22 Oct 15:50 Drafted §2.5 · v19.1 28 Oct 09:41 Imported 12 papers from Zotero · ★v19.2 28 Oct 11:20 New note: Retrieval
budget per query · v20 28 Oct 19:03 Chapter 2 complete (milestone) · v21 2 Nov 19:40 Organised reading notes · v21.1 4 Nov
10:20 Annotated Abernathy et al. 2020 · ★v21.2 4 Nov 16:10 New note: Meeting with Prof. Weber · v22 4 Nov 17:45 Sent to
supervisor (milestone) · ★v22.1 4 Nov 18:05 Removed 1 paper (Budgeted document summaries for multilingual search, Halloran et al. 2023) · ★v22.2 5 Nov 09:35
Added 2 papers (Dense Passage Retrieval, Ballard et al. 2020; + one more) · ★v22.3 5 Nov 10:20 Annotated Tessera + 2
papers · v23 5 Nov 11:02 · v23.1 13:10 autosave · ★v23.2 13:48 New note: Tessera critique · ★v23.3 14:12 Edited 3 notes ·
v24 14:32.

## Slices
| Slice | Findings | Branch |
|---|---|---|
| `write` | 1, 2 | `issue-4b/write` |
| `reader` | 3, 4, 5 | `issue-4b/reader` |
| `notes` | 6 | `issue-4b/notes` |
| `history-design` | Paper for 7, 8, 9 | (Paper only) |
| `history` | 7, 8, 9 (after approval) | `issue-4b/history` |
