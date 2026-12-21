# Issue 2b: Writing refinements (owner review of Issue 2)

> Read `00-overview.md` first, then `02-writing-typst-engine-preview-export.md` (this issue changes parts of it). Requires Issue 2 merged (PR #5).
> The owner tried Issue 2 and asked for these changes. They make writing feel like **one document instead of a set of files**, make the live preview behave like other Typst editors, and make Title & Front Matter (renamed **Document Settings**) easier to understand.
> Runs **before Issue 3**. Where this issue contradicts Issue 2, this issue wins; update the overview in the same PR.

**Two phases, in this order:**
1. **Design in Paper** (§A). Every visible change is first made in the Paper file "Thesis App" (page "Full Design"). Then **stop and show the owner** before/after screenshots of every changed artboard and wait for approval or corrections.
2. **Implement** (§B), with Paper as the spec as usual (`get_jsx` / `get_computed_styles`, never eyeballed). Screens are compared with the *updated* artboards.

---

## Owner feedback (the source of this issue)

| # | Feedback | Section |
|---|---|---|
| 1 | Text in the preview can't be selected: clicking or dragging moves the editor cursor instead. | §B1 |
| 2 | The preview only recompiles after a short pause. Other Typst editors recompile on every letter. | §B2 |
| 3 | `@` should first show the references (authors), then chapters, sections, figures… | §B3 |
| 4 | Remove the file tabs. Users shouldn't have to think about files. Make "New chapter" and "New figure" more prominent. Add a **Folder** view on the right (between Paper and Focus) with the full folder structure; double-click opens a file in the editor on the left. | §B4 |
| 5 | The separate Preview tab should contain only the preview (no file tabs, no sidebar) and open **directly in its own window**, so it can go on a second screen. | §B5 |
| 6 | Rename "Title & Front Matter" to **Document Settings**. | §B6 |
| 7 | Supervisor and First assessor are mapped to the wrong place on the page (and vice versa). | §B7 |
| 8 | Clicking the preview in Document Settings must not open the source. Clicking a page that can be toggled on/off highlights its toggle without changing it. | §B8 |
| 9 | Rename the "Front Matter" section to **Document Parts**. Make clear which parts come before the main text and which after, and allow dragging a part from before to after. | §B9 |

---

## §A Design changes in Paper (do these first)

Load the Paper guide (`get_guide("paper-mcp-instructions")`), keep the existing design language (tokens in overview §7, motion §8, the same components), and change the artboards below. Prefer duplicating existing nodes over redrawing. Name new artboards in the existing scheme.

| Artboard | Change |
|---|---|
| **03A Write** | **Tab strip removed.** In its place, a slim **document bar** (same 34 px row). Left: what is open, as a breadcrumb in plain language ("Chapter 3 · Retrieval Strategies"; for non-chapter files the file name, e.g. "refs.bib"), with a small "unsaved" dot. Right: two clearly visible buttons, **＋ New chapter** and **＋ Add figure** (secondary-button style, icon + label; not hidden in a "+" menu). Right-pane segmented control becomes **Preview · Notes · Paper · Folder · Focus** (Folder icon = folder outline from the icon set). The `@asa` popover shows **grouped** results (§B3): group header "References" (eyebrow style) with author-first rows ("Corrigan, Vogel, Costa, et al. · 2024" as the title line, "Tessera: Learning to Retrieve…" as the second line, key in accent mono), then "Chapters", "Sections", "Figures", "Tables". |
| **03C Write — Preview tab** → rename **03C Preview window** | A standalone macOS window (own traffic lights, no sidebar, no document bar, no editor): toolbar with document title + "Live · compiled in 38 ms · page 23 of 42", page canvas, page pill with zoom "− 100% +". Show it as a second window floating next to the main window (the gradient presentation stays). |
| **03E Write — Compile error** | Same chrome change as 03A (document bar instead of tabs, Folder segment). |
| **03F Write — Folder** (new, from 03A) | Right pane shows the **Folder** view: header "Folder" + "Reveal in Finder" icon button; tree of the project (folders `chapters/`, `figures/`, `notes/`, `library/` collapsed except `chapters/`; files `main.typ`, `template.typ`, `refs.bib`, `thesis.toml`, `dictionary.txt`). Rows 26 px like sidebar collection rows, disclosure chevrons, file-type icons, the open file highlighted (accent-soft row), a selected row (single click). Hint at the bottom: "Double-click to open · Drag images into figures/". Context-menu frame next to a row: Open, New file, New folder, Rename, Reveal in Finder, Move to Trash. |
| **03G Write — Selecting in the preview** (new, from 03A) | A sentence selected in the preview page (by dragging) with the native selection color (`--c-editor-selection`), cursor I-beam over text, and a small glass hint pill "Click to jump to the source · drag to select". |
| **03B / 03D** (Issue 3 artboards) | Update the chrome the same way (document bar instead of tabs, Folder segment). **03D Notes tab** loses its tab: the Notes pop-out becomes its own window, like 03C (record this for Issue 3, see §C). |
| **04A Title & Front Matter** → rename **04A Document Settings** | Toolbar title "Document Settings". Section "FRONT MATTER" → **"DOCUMENT PARTS"**, laid out as one list in reading order with a fixed, non-draggable **"Main text · 6 chapters"** row in the middle (distinct style: tinted row with a book icon, no toggle, no handle). Parts above it carry the eyebrow "BEFORE THE MAIN TEXT", parts below "AFTER THE MAIN TEXT" (e.g. Declaration of academic integrity, Bibliography, Appendix where the template supports them). Show one part mid-drag across the main-text row (lifted shadow, gap opening below it). Show a **highlighted** toggle row (accent-soft background pulse + accent outline) as the result of clicking the List of figures page in the preview, with the page outlined and its label pill ("List of figures"). Hint at the bottom of the preview: "Click a field or a page to find it in the settings". |
| **10A Settings** (Editor pane) | Live preview segmented: **Every keystroke** is selected (new default); "After 400 ms pause" remains as the alternative. |
| Every artboard with the project sidebar (01A–01E, 02A, 02B, 03A–03G, 04A, 05A, 05B, 06A, 07A, 07B, 08A, 09A, 09B) | Sidebar item "Title & Front Matter" → **"Document Settings"** (same icon). |

**Review gate.** Before changing an artboard, duplicate it onto a new page **"Before 2b"** (same name) so the owner can compare old and new in Paper. When done, list every changed/new artboard with a one-line summary for the owner (and attach `get_screenshot` images of the "Window" nodes in the report). Implementation starts only after the owner approves. Apply their corrections in Paper first.

---

## §B Implementation

### B1. Selectable text in the preview
- [ ] Engine: a new request `PageText { page }` returns the page's text runs (string + glyph boxes in pt, in reading order, with the source span of each run if known), cached by page hash next to the rendered page. Additive to protocol v2 (append the variant; bump `PROTOCOL_VERSION` to 3 and the components manifest `protocol` field).
- [ ] Preview: a transparent text layer over each page image (like pdf.js): native text selection, ⌘C copies plain text with line breaks between lines, ⌘A selects the page. Selection color `--c-editor-selection`. Placement accurate within 1 px at 100% zoom and at any zoom.
- [ ] Gestures (Manuscript preview and the preview window): **a single click jumps to the source** (as in Issue 2, with the line flash). **Dragging selects text** and never moves the editor cursor (a pointer that moves ≥ 4 px before release is a drag, not a click); double-click selects a word, triple-click a line, without jumping. ⌘-click on links still opens them. The cursor-sync bar (editor → preview) is unchanged. In **Document Settings** clicks never jump to the source (§B8).
- [ ] 03G hint pill appears once per project the first time the user drags in the preview, then never again (stored in `.thesis/ui.json`).

### B2. Recompile on every keystroke by default
- [ ] `EditorSettings::default().live_preview = LivePreview::Keystroke` (existing `settings.toml` files keep their stored value; settings written by Issue 2's defaults that were never changed by the user are migrated: add a `live_preview_user_set` flag).
- [ ] Coalesced per animation frame, one compile in flight + one pending (already implemented in Issue 2): measure with the `preview-perf` deep link and report p50/p95 (budget unchanged: p50 ≤ 60 ms, p95 ≤ 150 ms; Issue 2 measured p50 33 / p95 38 ms in a release build).
- [ ] 10A shows "Every keystroke" selected for a fresh install.

### B3. `@` shows references first, grouped
- [ ] New built-in completion provider for `@` (priority 5: above typst-ide's labels, below Issue 3's library provider at 10). Groups in this order, each with a header row (eyebrow style, not selectable):
  1. **References**: entries of the project's bibliography files (`refs.bib`, parsed in Rust with the `biblatex` crate; a new command `bib_entries(project_id)` returns key, authors (family names), year, title, venue, entry type; cached by file hash). Row: title line = "Corrigan, Vogel, Costa, et al. · 2024", second line = title, key in accent mono.
  2. **Chapters**, **Sections**, **Figures**, **Tables**, **Equations**, **Listings**: labels from `engine_document_info` (heading level 1 → Chapters, ≥ 2 → Sections; figure kind → Figures/Tables/Listings; equations), each row showing the number + caption/heading ("3.1 Sequence- vs. token-level retrieval", "Table 3.1 Retrieval granularity by model").
- [ ] Fuzzy matching (`nucleo`-style, in TS or via a Rust command) over key, authors, title, caption; groups keep their order, rows inside a group are ranked by match quality. Empty groups are hidden. Footer: "References · 3 of 17" for the active group + key hints.
- [ ] The completion framework must support group headers (extend `CompletionResponse` with `groups` or a `group` field per row; Issue 3's library provider will reuse it for "From your Library").
- [ ] Typing `@` alone (explicit or after a space) opens the popover with the first 5 references and the chapters.

### B4. No file tabs; New chapter / Add figure; Folder pane
- [ ] Remove the tab strip (and tab state from `.thesis/ui.json`; keep per-file cursor/scroll). The editor shows **one file at a time**. Navigation: sidebar OUTLINE (chapters), the Folder pane (everything else), ⌘P quick open (new: fuzzy file switcher in the glass palette style, lists project files with chapter titles first), and **Back/Forward through recently opened files with ⌘← / ⌘→** (owner decision). While the text editor has focus, ⌘← / ⌘→ keep their macOS meaning (start/end of line), so there Back/Forward is **⌃⌘← / ⌃⌘→** (as in Xcode); both shortcuts work everywhere else (preview, Folder pane, outline). ⌘[ / ⌘] stay the app-wide view navigation from Issue 1. Menu: Go › Back to Previous File / Forward to Next File. The document bar shows ‹ › buttons for the same history.
- [ ] Document bar (03A): breadcrumb of the open file (chapter number + title from the outline, or the file name), unsaved dot, **＋ New chapter** (existing flow: prompt for a title → `outline_create_chapter` → opens it) and **＋ Add figure** (existing `doc_add_figure` flow; inserts the snippet at the cursor; disabled with a tooltip when the open file isn't a `.typ`).
- [ ] **Folder** right pane (03F), registered via `registerRightPane("folder", …)` (add `"folder"` to `RightPaneId`; segmented order Preview · Notes · Paper · Folder · Focus):
  - Tree from a new command `files_tree(project_id)` (folders + files, hidden: `.git`, `.thesis`, `exports/`), live-updated from `fs://changed`.
  - Single click selects; **double-click opens** the file in the editor on the left (text files in the editor; images and PDFs open a read-only viewer in the editor area with "Insert as figure"; other files: "Open with default app").
  - Keyboard: ↑↓ move, →/← expand/collapse, ↩ open, Space Quick Look (`qlmanage -p`), ⌫ move to Trash (with confirmation).
  - Context menu: Open, New file, New folder, Rename, Reveal in Finder, Move to Trash. Renaming/moving a chapter file keeps `thesis.toml` and the `#include` in `main.typ` in sync (reuse the outline rename logic).
  - Drag image files from Finder onto `figures/` copies them there.
- [ ] Remove the "+" tab menu and every reference to tabs in the code (editor-core tabs, tab drag, ⌘W closes the window again, ⌘⇧[ / ⌘⇧] removed).

### B5. Preview in its own window
- [ ] The pop-out ↗ in the preview header (and the Preview segment's ⌥-click, and a new menu item View › Open Preview in New Window ⇧⌘P) opens the **preview window** (03C): only the preview (toolbar title + live status + page pill with zoom), no sidebar, no document bar, no editor. Remove the in-editor Preview tab.
- [ ] The window shares the main window's write session (no second `write_open`; it subscribes to the same project events). Closing the project or the main window closes it. Window size/position and zoom are restored per project (Tauri window state). While the preview window is open, the right pane in the main window defaults to Folder (the user can still switch back).
- [ ] Cursor sync, click/drag behavior (§B1) and keyboard (⌥↑/⌥↓, ⌘+/⌘−/⌘0) work in the window. Click to source brings the main window to the front.

### B6. "Title & Front Matter" → "Document Settings"
- [ ] Rename in the sidebar, toolbar, Go menu (`go.frontmatter` label "Document Settings", ⌘5), ⌘K palette entries, settings search, empty states, overview §1.1/§1.2 and Issue 2 references. Internal ids (`frontmatter_*` commands, `project:frontmatter` route) stay to avoid churn; only labels change.

### B7. Exact field ⇄ page mapping (Supervisor / First assessor)
- [ ] Root cause: Issue 2 maps form fields to the page by matching the field's string against page text, so two fields with the same value ("Prof. Dr. Anna Weber" as Supervisor and First assessor) resolve to the first match.
- [ ] Fix at the source: the template adapters wrap every rendered field value in a labeled element (`#box[…] <tw-field:supervisor>` or a `metadata` marker pair around it), for every field in `template.toml [[fields]]`, in both templates (Münster, Plain Report). The engine resolves field ⇄ position through these labels (introspection), not text matching. Keep the content-matching fallback only for templates without markers.
- [ ] Test: two fields with identical values map to two different boxes; clicking each on the page focuses the right field.

### B8. Document Settings preview clicks
- [ ] Clicking in the Document Settings preview **never opens the source** (no `editorNav` from this view). Click on a field's text → focus + flash that field (as in Issue 2). Click on a page that belongs to a **toggleable part** (abstract, table of contents, acknowledgements, lists of figures/tables, declaration, …) → scroll the matching Document Parts row into view and **highlight** it (accent-soft pulse + accent outline for ~1.2 s, `fade.base`); the toggle value does **not** change. Clicks elsewhere do nothing.
- [ ] Template adapters mark the first page of every part with a label `<tw-part:<key>>`; the engine reports these in `DocumentInfo.labels` (kind `part`) with their page, so the UI maps page → part.

### B9. Document Parts: before and after the main text
- [ ] Rename the section to **Document Parts**. One list in reading order with the fixed **Main text** row in the middle (04A); eyebrows "Before the main text" / "After the main text".
- [ ] Movable parts can be dragged within and across the two groups (same drag physics as Issue 2: 1:1, `spring.default` neighbors, `spring.momentum` drop; keyboard ⌥↑/⌥↓ crosses the main-text row too). Fixed parts (Münster: Abstract and Table of contents before; Bibliography after) have no handle.
- [ ] Data model: `config.parts-before` and `config.parts-after` arrays of part keys in `template.typ` (toggle state stays in `config.front-matter.<key>`), written with AST-precise edits (`templates::config`). Migrate Issue 2's `front-matter` ordering on first open (one AST edit, keeps comments). `template.toml [[front_matter]]` gains `placement = "before" | "after" | "either"` per part; the UI only allows drops the template supports.
- [ ] Templates honor both arrays (Münster adapter + Plain Report); the engine's `front_matter_pages` / body word count keep working (the `<tw-front-matter-end>` label stays right before the main text, and a new `<tw-back-matter-start>` label marks the start of the parts after it).
- [ ] Rename the IPC DTOs' user-facing labels accordingly ("Document parts"); command names stay.

---

## §C Effects on later issues (update those files in this PR)
- **Issue 3**: the Notes pane stays a right pane (03B); the **Notes tab (03D) becomes a Notes window** like the preview window (no tabs exist anymore). The library `@` provider (priority 10) adds a "From your Library" group **above** "References" using the grouped completion API from §B3, and merges library papers with refs.bib entries by key. ⌘↩ "open in new tab" in the ⌘K palette becomes "open in the editor".
- **Issue 4**: History's "front matter only → 'Updated title page'" summary rule now also covers Document Parts changes ("Updated document parts").
- **Issue 5**: the motion/a11y audit includes the Folder pane, the preview window and the Document Parts drag across the main-text row.

---

## Acceptance criteria
- [ ] §A: every artboard in the table is updated/created in Paper (originals kept on the "Before 2b" page), and the owner approved them before §B started.
- [ ] Dragging over a sentence in the preview selects it and ⌘C copies exactly that text; dragging never moves the editor cursor; a single click jumps to the source (Manuscript and preview window only, never in Document Settings).
- [ ] Fresh install: typing a letter updates the preview without pausing (report p50/p95 with `preview-perf`).
- [ ] Typing `@` in chapter 3 shows References first (author-first rows), then Chapters, Sections, Figures, Tables; `@cor` narrows to the Tessera reference.
- [ ] No file tabs anywhere. New chapter and Add figure are one click from the document bar. ⌘← / ⌘→ (⌃⌘← / ⌃⌘→ inside the editor) step back and forward through opened files. Folder pane lists the project; double-click opens `refs.bib` in the editor; renaming a chapter file there keeps the build working.
- [ ] The preview opens in its own window, which can be moved to a second screen; it follows typing and cursor sync, and closes with the project.
- [ ] "Document Settings" everywhere in the UI.
- [ ] With identical Supervisor and First assessor values, focusing each field outlines a different place on the title page, and clicking each place focuses the right field.
- [ ] In Document Settings, clicking the preview never navigates away; clicking the List of figures page highlights its toggle without changing it.
- [ ] Document Parts shows Before / Main text / After; dragging the Declaration from after to before (and back) moves its pages accordingly in the preview and in the exported PDF.
- [ ] Screens 03A, 03C (window), 03E, 03F, 03G, 04A, 10A match the updated Paper artboards (`.context/screens/issue-2b/`); remaining differences listed in the PR.
- [ ] All checks green (`cargo fmt/clippy/test`, `pnpm typecheck/test/lint`, bindings fresh, `--smoke`), plus tests for: `PageText` geometry, grouped `@` provider ordering/filtering, `bib_entries`, `files_tree` + rename sync, field markers with duplicate values, page → part mapping, parts before/after AST edits + migration.
