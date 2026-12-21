# Issue 3b: Research refinements (owner review of Issue 3)

> Read `00-overview.md` first, then `03-research-library-reader-notes-citations.md` (this issue changes parts of it).
> Requires Issue 3 (PR #7). Where this issue contradicts Issue 3, this issue wins; update the overview in the same PR.

**Three phases, in this order:**
1. **Design in Paper** (§A): every visible change is made in the Paper file "Thesis App" first (originals kept on
   page "Before 3b"). Then **stop and show the owner** before/after screenshots and wait for approval.
2. **Update this document** with the approved design (artboard names, any owner corrections).
3. **Implement** (§B) with Paper as the spec.

---

## Owner feedback (2026-11-18)

| # | Feedback | Section |
|---|---|---|
| 1 | Library: the checkbox column is unnatural. Normally you click a paper and open it; multi-select only when you ask for it. Selecting several papers should let you open them all (and switch between them in the reader) or cite them all. | §B1 |
| 2 | Library toolbar: remove Filter/sort, Grid view and Inspector toggle. Sort by clicking the column headers; "Cited in" sorts by chapter (Ch 1, Ch 2, …, uncited last). | §B1 |
| 3 | Reader: highlighting text (and the Comment tool) doesn't work; only Area works. | §B2 |
| 4 | Reader zoom: max 200%. When zoomed, the page is cut off at random places (page and background have the same color) and margin notes misbehave. Make it scrollable and make the page edge visible. | §B2 |
| 5 | "Cite ⌘⇧C" in the reader and "Cite in Chapter 3" in the library are unclear and unnecessary: you cite while writing. | §B3 |
| 6 | Paper note (reader left panel): the formatting controls of Notes (checklists, headings, `@` cites, `[[links]]`) should be there too, visibly. | §B4 |
| 7 | Notes: show a paper's highlights and margin notes below the note (Notes view and Notes window), so everything is in one place. | §B5 |
| 8 | Write: the Preview and Notes icons are the same. | §B6 |
| 9 | Notes pane: double-clicking a note opens the full note (with the highlights below). | §B6 |
| 10 | Paper pane: confusing. You don't see what you wrote on highlights, and it's unclear how to change the paper. | §B6 |
| 11 | Citations: same as Library: no checkboxes by default (Select mode), remove the search/filter/inspector icons, a search field like the Library's, inspector always on, sortable columns (Reference, Year, Used in by chapter, Status). | §B7 |

Kept as is (owner likes it): paper note headline/relevance/"Used in", Area highlights, zoom pill, Reading queue.

---

## §A Design changes in Paper

| Artboard | Change |
|---|---|
| 01A Library, 01E Search, 00G All Papers | No checkbox column. Toolbar: search field, **Select**, + Add Paper (Filter/Grid/Inspector buttons removed). Sortable headers with an arrow. Inspector: "Open Paper" only. |
| **01I Library — Select mode** (new) | Checkboxes, "Done", batch bar: Open · Cite · Add to collection · Export BibTeX · ×. |
| 01G Grid view | Removed (moved to "Before 3b"). |
| 01D Reading | Inspector without "Cite in Chapter 3". |
| 02A Read | No Cite button. Open-papers switcher in the title area ("… ⌄ · 1 of 3", ‹ ›). Paper note Summary with the Notes formatting bar. |
| **02C Read — Zoomed in** (new) | 200 % (max), page as a white sheet on the `--c-canvas` background with margins + shadow, horizontal scrolling, margin notes aligned. |
| 07A Notes, 03D Notes window | "Highlights & margin notes · N" section below a paper note's body. |
| 03A, 03B, 03E–03I | Distinct Notes icon in the right-pane segmented control. |
| **03J Write — Note opened in the pane** (new) | Double-clicked note in the Notes pane: "‹ Notes", full note, highlights section, actions. |
| 03H Paper pane | Paper picker ("Follow cursor" + papers cited in this chapter + recent), "Cited nearest your cursor" line, readable margin-note cards. |
| 08A Citations (+ 08B background) | No checkboxes; search field; Select; no search/filter/inspector icons; inspector always on; sortable headers. |
| **08C Citations — Select mode** (new) | Checkboxes + batch bar: Copy cite keys · Copy BibTeX · ×. |

### Approved design (2026-11-18)
§A is **done and approved** by the owner (originals on page "Before 3b", incl. 01G Grid view). Paper ids (page `p-7-0`):
01A `I3K-0` · 01B `MOH-0` · 01C `MOI-0` · 01D `MOJ-0` · 01E `QBX-0` · 01F `YV8-0` · 01H `ZMD-0` · **01I `11NG-0`** ·
00G `Y46-0` · 00E `MOL-0` · 10A `MOM-0` · 02A `IF2-0` · 02B `IJ4-0` · **02C `12PZ-0`** · 03A `IN6-0` · 03B `IXE-0` ·
03D `M1Q-0` · 03H `ZXI-0` · **03J `148R-0`** · **03K `14LG-0`** · 07A `JRC-0` · 08A `JXT-0` · 08B `10P5-0` · **08C `158Q-0`**.

Owner corrections and decisions (all applied in Paper):
- Inspector buttons are normal size and right-aligned: Library "Open Paper" (00G: "Add to project…" + "Open Paper"),
  Reading "Continue" (no page in the label).
- Reader: **no gray canvas**; the page sits on white. The paper-note panel and the margin-note cards **float above
  the page** as white cards with the glass-menu shadow (`--sh-glass-menu`), radius 14 / 12. When the page is wider
  than the window (zoom up to 200 %), it scrolls horizontally *under* the floating cards.
- Open papers: title popup ("Open papers · 3", "Opened together from the Library") + "‹ 1 of 3 ›"; ⌃⇥ next, ⌘W
  closes the current paper (last one → back to where you came from).
- All batch bars use the glass floating-pill style (overview §7.3).
- Search results (01E) stay in relevance order; clicking a header switches to that sort.
- 01B (importing) stays sorted by recently added (no header arrow).
- "Cite in Chapter N" and the reader "Cite" button are removed everywhere, incl. dimmed backgrounds.
- The new speech-bubble Notes icon is used everywhere Notes appears (sidebar item, right-pane segmented, windows).

---

## §B Implementation (after approval)

### B1. Library: click to open, Select mode, header sorting
- [ ] Single click selects (inspector follows), double-click / ↩ opens the reader, arrow keys move. ⌘-click / ⇧-click
      still extend the selection (power users) and switch to Select mode automatically.
- [ ] **Select** button toggles Select mode (checkbox column, "Done", Esc leaves). Batch bar: **Open** (opens all
      selected in the reader, see B2), Cite (inserts `@a @b` at the last cursor), Add to collection, Export BibTeX.
- [ ] Remove the toolbar Filter/sort menu, Grid view (and `01G`) and the Inspector toggle. Below 1280 px the inspector
      still collapses automatically (overview §7.4) — then the row's double-click is the only way in.
- [ ] Header sorting for every column; CITED IN sorts by the first chapter a paper is cited in (outline order), uncited
      last. Same for 00G (+ PROJECT) and 01E.

### B2. Reader: text highlights, zoom, several open papers
- [ ] Fix text selection → selection pill → highlight in all 4 colors, Add note, Quote; and the Comment tool / ⌥-drag
      section note. Add an end-to-end UI test that drags over text on a real PDF page and creates a highlight.
- [ ] Zoom range 50–200 %. No gray canvas: white reading area; paper note + margin notes are floating cards (02A/02C).
      The page scrolls horizontally under the cards when wider than the window, never clipped without a way to reach
      it. Margin notes and leader lines stay aligned at every zoom and while scrolling.
- [ ] Open papers: Select mode → Open opens all selected papers as one ordered list in the reader (opening a single
      paper replaces the list). Title popup + ‹ › / ⌃⇥ switch between them; each keeps its page and zoom. Leaving
      the reader clears the list.

### B3. Remove the "cite from outside the editor" buttons
- [ ] Remove "Cite ⌘⇧C" (reader toolbar), "Cite in Chapter N" (library + reading inspectors) and the ⇧⌘C menu item.
      Citing happens in the editor (`@` completion), in Select mode (batch Cite), and via "Quote in Ch N" on a
      highlight (kept: it carries the page and text).

### B4. Paper note = a real note editor
- [ ] The reader's Summary (and Open questions) use the Notes live-preview editor with the same formatting bar and
      `@` cite / `[[` link completion; stored in the paper toml as today (markdown in `summary`).

### B5. Highlights below paper notes
- [ ] Notes view (07A) and Notes window (03D): a paper note shows "Highlights & margin notes · N" below its body
      (02B item style, "p. N ↗" opens the reader at that highlight). Read-only here; editing happens in the reader.

### B6. Writing: icons, Notes pane, Paper pane
- [ ] Distinct Notes icon (from Paper) everywhere Notes appears (sidebar, right-pane segmented, windows).
- [ ] Notes pane: double-click a card → full note in the pane (03J) with "‹ Notes" back, highlights section, actions.
- [x] Paper pane (03H/03K): "Cited nearest your cursor · line N" + picker (Follow cursor / Cited in this chapter /
      Recently opened). **Owner change (2026-11-18, applied in Paper):** a "Search papers…" field like the Notes pane
      (any library paper; picking pins it), **no margin notes** (only the page with its highlights), and zoom in the
      page pill ("‹ 4 / 19 › | − 100% +"; 100 % = page fits the pane, up to 300 %, scrolls sideways).
      **Second owner pass (2026-11-19, in Paper):** no "Cited nearest your cursor · line N" line and no page number in
      the header (the pill has it); pinch and ⌘/⌃-scroll zoom too; the pane is read-only (no new highlights, no pill)
      and hovering a highlight shows its note in a glass card under it. Picking a paper note in the Notes pane shows
      its paper here (and pins it); the pin survives switching panes.
- [x] Notes pane: each card has "Open note" (same as a double-click) instead of "Line N"; an opened note (03J) stays
      open while switching panes; 03J lists all highlights (no "Show N more").

### B7. Citations: same interaction model as the Library
- [ ] No checkbox column by default; Select mode + batch bar (Copy cite keys, Copy BibTeX); search field (FTS over key,
      title, authors) instead of the search/filter/inspector icons; inspector always visible; header sorting
      (Reference, Year, Used in by chapter order with unused last, Status by severity).

---

## Acceptance criteria
- [ ] §A done and approved by the owner; this document updated with the approved artboards.
- [ ] Library and Citations open with no checkboxes; clicking selects, double-click opens; Select mode works with the batch bars.
- [ ] Selecting 3 papers → Open → the reader shows "1 of 3" and switches between them, each keeping its page.
- [ ] Dragging over text in the reader shows the selection pill; all 4 colors, Add note, Quote and the Comment tool work.
- [ ] Zoom stops at 200 %; at 200 % the page scrolls horizontally, its edges are visible, margin notes stay aligned.
- [ ] No Cite button in the reader toolbar, no "Cite in Chapter N" in inspectors.
- [ ] Paper note editor has the Notes formatting bar; `@` and `[[` complete.
- [ ] Notes view / window show the paper's highlights and margin notes below a paper note.
- [ ] Preview and Notes icons differ; double-click in the Notes pane opens the full note; the Paper pane can switch papers and shows margin-note text.
- [ ] Every column in Library and Citations sorts; "Cited in"/"Used in" sorts by chapter, unused last.
- [ ] Screens 01A, 01I, 01D, 02A, 02C, 03B, 03H, 03J, 07A, 03D, 08A, 08C match Paper (`.context/screens/issue-3b/`).
- [ ] All checks green (`cargo fmt/clippy/test`, `pnpm typecheck/test/lint`, bindings fresh, `--smoke`).

---

## Agents (parallel slices)
Same environment, robustness and git rules as `03-agent-brief.md` (commit + push every ≤ 15 min, status in
`docs/plan/03b-status.md`), lead branch **`bangkok/issue-3b`**, slice branches `issue-3b/<slice>`.

| Slice | Owns | Port |
|---|---|---|
| `tables` | B1 + B7 + B3 for library/reading: `ui/src/features/{library,citations,reading}/**`, shared table/select-mode pieces, Notes icon in the sidebar (`ui/src/shell/**` nav icon only) | 1481 |
| `reader` | B2 + B3 reader part + B6 Paper pane: `ui/src/features/reader/**`, reader-related Rust (if any) | 1482 |
| `notes` | B4 + B5 + B6 Notes icon/pane: `ui/src/features/notes/**`, `ui/src/design/icons/**` (new Notes icon, shared with the others), write right-pane segmented icon | 1483 |
