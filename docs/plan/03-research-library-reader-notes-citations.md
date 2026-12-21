# Issue 3: Research: Library, Reader, Notes, Citations & Search

> Read `00-overview.md` first. Requires Issue 1 merged. Editor integrations (§9) require Issue 2 merged. Everything else can run in parallel with Issue 2.
> This issue builds everything before and beside writing: collecting papers (drag-drop, DOI/arXiv paste, BibTeX, Zotero), automatic metadata and cite keys, a fast PDF reader with highlights and margin notes, a reading queue, notes that link papers and manuscript, a bibliography-health view that keeps `refs.bib` in sync, citation autocomplete in the editor, and the global ⌘K search.

**Artboards in scope:** 01A Library · 01B Library: Dropping PDFs · 01C Library: Add Paper sheet · 01D Reading: Reading queue · 01E Library: Search results · 02A Read: Paper + Margin Notes · 02B Read: Highlights · 03B Write: Notes beside the text · 03D Notes window (a window since Issue 2b; was "Notes tab") · 07A Notes · 07B Notes: Search results · 08A Citations · 00F Search: ⌘K palette · onboarding step 7 (design gap, see overview §1.3) · 10A Settings › **Citations** and **Library & PDFs** panes · home views **All Papers** / **All Notes** (cross-project, reuse Library/Notes UIs).

---

## 1. Library model & storage (`crates/library`)

### 1.1 Model
- [ ] Paper = `library/papers/<citekey>.toml` (schema in overview §5.2). PDFs content-addressed in `library/pdf/<sha16>.pdf`. Adding the same PDF to another project uses APFS `clonefile` (zero extra disk; fallback copy).
- [ ] Collections in `thesis.toml`:
  ```toml
  [[collections]]
  id = "retrieval"; name = "Retrieval"; color = "#2F6BEB"
  [[collections]]
  id = "to-read"; name = "To Read"; special = "queue"     # rendered with the ring dot; = Reading › Up next
  ```
  Collection colors palette: `#2F6BEB`, `#7FA3F2`, `#B9CBF7`, plus 5 additional muted hues the agent picks from the same blue family + neutral gray. Keep the sidebar calm.
- [ ] `LibraryService` (Rust): CRUD, rename cite key (renames file, updates refs.bib, offers "Update 3 citations in the manuscript" via AST-aware replace of `@old` → `@new`), set collection, reading state, highlights CRUD, attachments, merge duplicates.
- [ ] Indexing into `app.db` (`papers`, `highlights`, FTS tables). PDF full text extracted once at import (pdfium, `spawn_blocking`) into `fts_papers.fulltext`. Rebuild for 300 papers < 3 s (text cached in `.thesis/cache/text/<sha>.txt.zst`).
- [ ] **Cited in** computation: `typst-tools::scan_citations(files)` finds `@key`, `@key[…]`, `#cite(<key>)`, `#cite(label("key"))` per chapter file with line numbers (fast syntax scan, no engine). Updated incrementally on buffer changes (debounced 500 ms). Feeds "Ch 2 Ch 3" chips, the Citations view and "Cited" filters.

### 1.2 Cite keys
- [ ] Pattern (configurable in Settings › Citations, default): `{author}{year}{shorttitle}` where `author` = first author's family name lowercased & ASCII-folded (ü→u, ß→ss), `shorttitle` = (a) the prefix before ":" if the title starts with a short name (≤ 12 chars, e.g. "Quarry:", "Tessera:" → `realm`, `selfrag`), else (b) a parenthesized acronym in the title, else (c) the first significant word (stop-words: a, an, the, on, of, for, to, in, and, with, via, is, are, how, what, when, towards, from, by). Collisions append `b`, `c`… Imported keys (BibTeX/Zotero/Better BibTeX) are kept as-is.
- [ ] Editable everywhere a key is shown with a pencil (01C) → validation (charset `[A-Za-z0-9_:\-.]`, uniqueness) → rename flow above.

### 1.3 refs.bib sync (two-way)
- [ ] `refs.bib` contains **all papers of the project** (so any key typed compiles; Typst prints only cited ones). Header comment `% Managed by Paper Writer — entries below the marker are kept verbatim`. Deterministic formatting (sorted by key, aligned `=`), written atomically, debounced 300 ms after library changes.
- [ ] Entries in refs.bib whose key is **not** in the library are preserved verbatim below the marker and shown in Citations with status "Not in library · Add".
- [ ] Manual edits to refs.bib (detected by watcher) are parsed with `biblatex`; changed fields are merged back into the corresponding paper toml (field-level last-writer-wins), then refs.bib is re-normalized.
- [ ] BibTeX generation from the model (`entry_type`, fields; `bibtex_extra` round-trips unknown fields).

---

## 2. Import pipeline (`crates/library::import`, `crates/pdf`)

### 2.1 Sources
| Source | Entry point | Notes |
|---|---|---|
| Drag & drop PDFs (01B) | anywhere in project window; library list is the drop target | multiple files; folders recurse |
| Paste (⌘V) | in Library: DOI, arXiv URL/id, doi.org URL, BibTeX text, or a PDF file from Finder | "⌘V TO PASTE" hint in the drop banner |
| Add Paper sheet (01C) | toolbar "+ Add Paper" | DOI/arXiv/title field with live lookup |
| BibTeX file | 01C footer "Import BibTeX file…" | `file = {…}` fields (JabRef/Zotero) attach PDFs if paths exist |
| Choose PDFs | 01C footer "Choose PDFs…" | file picker |
| Zotero | 01C footer "Import from Zotero…" + onboarding step 7 | see §2.4 |

### 2.2 Pipeline (per item; runs on a bounded worker pool of 4, progress via channel/events)
1. **Ingest**: hash PDF (sha256), dedupe by hash (skip with "Already in library" toast) and by DOI/arXiv id/normalized title.
2. **Extract** (`crates/pdf`): PDF info dict + XMP; text of pages 1–2; regexes for DOI (`\b10\.\d{4,9}/[-._;()/:A-Za-z0-9]+`), arXiv (`arXiv:\s?(\d{4}\.\d{4,5})(v\d+)?`, legacy `[a-z\-]+/\d{7}`); title candidate = largest font-size text block on page 1 (pdfium text objects with font size). Page count. First-page thumbnail (PNG 240 px) cached.
3. **Resolve metadata** (`crates/library::resolvers`, all via one `reqwest` client, 8 s timeout, 2 retries, user-agent "paper-writer/x.y (mailto:…optional)"): DOI → Crossref `/works/{doi}`; arXiv → `export.arxiv.org/api/query?id_list=` (Atom via `quick-xml`) and, if published, its DOI → Crossref for the venue; title only → Crossref `query.bibliographic` + Semantic Scholar `/graph/v1/paper/search` → accept if normalized title similarity ≥ 0.92 and first author matches; otherwise keep extracted data and mark `needs_review`.
4. **Open-access PDF** (only for DOI/arXiv/title adds without a file): arXiv PDF → Semantic Scholar `openAccessPdf` → Unpaywall (only if the user set an email in Settings). Downloaded PDFs are verified as PDF (magic + pdfium load) before storing.
5. **Write** paper toml + PDF; generate cite key; index; update refs.bib; emit `library://changed` with the new row (UI inserts it with the "NEW" badge and accent-soft flash, overview §8 rule 7).
- Offline: steps 3–4 are queued and retried automatically when online (row shows "Fetching metadata…" with shimmer bars as in 01B, then "Offline · will retry" after 10 s).

### 2.3 UI states
- **01B dropping**: while dragging files over the window, the list area gets the dashed accent drop border (1.5 px, radius 14, tint `#2F6BEB0A`), a centered card "Drop to add N papers" (download icon in an accent-soft circle, 20/700 title, 13 muted subtitle "Metadata, cite key and BibTeX are filled in automatically"), and the drag preview shows a stacked-PDF thumbnail with a count badge. Header line becomes "12 of 130 papers · sorted by recently added · **2 importing**" (accent). Pending rows render on top with a spinner + "Fetching metadata…" + filename mono + shimmering placeholder bars.
- **01C Add Paper sheet**: eyebrow "ADD PAPER", right "Adds to Master's Thesis library"; label "Paste a DOI, arXiv link or title"; BigTitleField with scheme part muted (`https://` grey, rest dark); live status at right ("✓ Found on arXiv" green / spinner "Looking up…" / "No match: add manually"); result card: thumbnail 72×96, title 18/600, cite key (accent mono) + pencil, authors · venue · year, line "📄 PDF found (open access) · 26 pages · BibTeX ready" (green file icon); rows: Collection select (colored dot), "Add to To Read" toggle ("Shows up in Reading · Up next"); footer links Import BibTeX file… / Choose PDFs… / Import from Zotero…, Cancel, **Add Paper** (⌘↩). Lookup debounced 250 ms; results cached per query.

### 2.4 Zotero import
- [ ] Locate `~/Zotero/zotero.sqlite` (or user-picked). Copy DB (and `better-bibtex.sqlite` if present) to a temp dir (Zotero locks it), open read-only.
- [ ] Map items (journalArticle, conferencePaper, preprint, book, bookSection, thesis, report, webpage), fields (title, date→year, DOI, url, publicationTitle/proceedingsTitle→venue, pages, abstractNote, extra), creators (ordered), collections (→ our collections; offer "Import collections"), attachments (`storage/<key>/<file>.pdf` or linked file paths).
- [ ] Cite keys: Better BibTeX key if available (DB or `Citation Key:` line in `extra`), else our pattern.
- [ ] **Stretch (do it if time permits):** import Zotero 7 PDF annotations (`itemAnnotations`: highlight text, color, pageIndex, position rects) as our highlights.
- [ ] Preview step before importing: "214 items · 197 PDFs · 6 collections" with checkboxes for collections; progress with ETA; summary toast.

### 2.5 Onboarding step 7 "Bring your papers" (insert into Issue 1's registry at index 6)
Same layout as 11C: title "Bring your papers", subtitle "Import your existing library so you can cite from day one. You can always add more later." RadioCards: **Zotero** (auto-detected: "Found 214 items in Zotero", else disabled hint "Zotero not found"), **BibTeX file**, **Folder of PDFs**. Primary "Import" (runs in background; Continue is immediate), secondary "Skip for now". Result feeds the 11G summary row ("214 papers imported from Zotero").

---

## 3. Library views (01A, 01E, All Papers)

- [ ] Toolbar: NavArrows, title "Library" + "128 papers · 1,412 highlights", search field "Search library ⌘F" (240 px pill; focus = accent ring 1.5 px + clear ⓧ), tool group [Filter (sort/filter menu) | Grid view | Inspector toggle], primary "+ Add Paper".
- [ ] Sub-header: "**10** of 128 papers · sorted by recently added" + segmented filter All | Unread | Annotated | Cited.
- [ ] **Table** (`VirtualTable`): columns ☐ (18) · TITLE (flex) · YEAR (70) · READ (110: 48×3 bar + "Done"/"72%"/"Unread") · CITED IN (100: "Ch 2" chips: accent text on `#EAF0FD`, 11/600, radius 5, padding 2×6). Row height 52, title 13/500, second line cite key (accent mono 11.5) · authors "Abernathy, Ferraro, Hargrove, et al." · venue. Selected row bg `#EAF0FD` radius 10. Column header eyebrows (Geist Mono). Sort by clicking headers (Title, Year, Read, Added).
- [ ] Selection: click, ⌘-click, ⇧-click, ⌘A, checkbox column, arrow keys (inspector follows). Space = Quick Look (reader in a sheet). Enter = open reader. ⌫ = remove (with undo toast, not a dialog).
- [ ] **Batch bar** (01A) when ≥ 2 selected: glass floating pill bottom-center: "2 selected | ❞ Cite | ⊞ Add to collection | ⤓ Export BibTeX | ×". Cite inserts `@a @b` at the last cursor in the current chapter (Issue 2 editor API `insertAtLastCursor`), toast "Cited in Ch 3 · line 24 · Undo".
- [ ] **Inspector** (340): rendered first page thumbnail on canvas tile (radius 12), title 17/700, cite key accent mono, authors + "— NeurIPS 2020" muted, key/value rows with eyebrow keys (CITE KEY + copy icon, COLLECTION with dot, PAGES "19 · added 3 Oct", VERSIONS "arXiv v4 → camera-ready"), **Highlights** section ("24 · 6 notes"): first 3 highlights as serif quotes with colored 3 px left bars, notes as accent "↳ Note — …" lines. For freshly imported papers the section is **BibTeX** ("Generated · Copy") with a syntax-colored mono block (01B). Footer buttons: primary "Open Paper", secondary "Cite in Chapter 3" (chapter = current/last-edited chapter).
- [ ] **Grid view**: 4-column cards with page thumbnails, title, key, read bar.
- [ ] **Search (01E)**: typing filters live (≤ 16 ms per keystroke via FTS5 + nucleo re-rank); header "6 results for '**retrieval**' in 128 papers"; scope chips "Search in [Title] [Authors] [Abstract] [Highlights]" (multi-toggle, accent-soft when on); matches highlighted in accent 600 in titles; rows matched via highlights show an extra line with a yellow bar: "Highlight: '…**retrieval** over a document index…' p. 3". Esc clears.
- [ ] Sidebar COLLECTIONS: counts live; drop papers onto a collection (drag rows) with a spring "absorb" animation; context menu rename/recolor/delete; "+ New collection" on hover of the section header.
- [ ] **All Papers** (home): the same table across all projects with a "Project" column; actions "Add to project…".

---

## 4. Reading queue (01D)

- [ ] Toolbar title "Reading" + "3 in progress · 17 to read"; tool group.
- [ ] **In progress** (sorted "Most recently opened first"): large rows (thumbnail 54×70 with colored highlight hints, title 14/600, key, authors · venue year, progress bar 180×3 + "page 4 of 19 · 21%", right "2h ago" and accent "Continue ›"). Selected row accent-soft card radius 14.
- [ ] **Up next** "From To Read · 17", "Drag to reorder": numbered rows (number, title, key · authors · venue, "26 pages", "added today"); drag to reorder with 1:1 tracking + `spring.momentum` drop; writes `reading.queue_position`. "Show all 17 ›".
- [ ] Inspector variant: PROGRESS "page 4 of 19 · 21%", OPENED "2h ago · read for 14 min", **Where you left off** "p. 4 · 24 highlights" with the highlights nearest to the last page; buttons "Continue on p. 4" (primary) / "Cite in Chapter 3".
- [ ] Reading time tracking: counts while the reader is visible, the window is focused and there was input/scroll in the last 2 min. Stored in the paper toml (`seconds_read`), flushed every 60 s.

---

## 5. PDF reader (02A, 02B) (`crates/pdf` + `ui/src/features/reader`)

### 5.1 Rendering engine
- [ ] `pdfium-render` with the **bundled PDFium** dylib (prebuilt from `bblanchon/pdfium-binaries`, placed in `Contents/Frameworks`, loaded at startup; Windows DLL later). One PDFium instance on a dedicated thread (PDFium is not thread-safe); requests queued with priority (visible tiles first, cancel off-screen).
- [ ] Tiles: 512×512 px at `scale = zoom × devicePixelRatio`, encoded PNG (fast compression) and served via `twpdf://<project-id>/<sha>/<page>/<scale>/<tx>_<ty>.png`, cached in memory LRU (256 tiles) + disk cache (`cache/tiles`, LRU 1 GB). Low-res full-page preview (scale 0.25) shown instantly while tiles load. Zoom changes keep the old tiles scaled until the new ones arrive (no blank flash).
- [ ] Text layer per page: `PdfPageText` chars with bounds, grouped into words and lines → compact JSON `{ w, h, lines: [{ y0, y1, words: [[x0, x1, "text"]] }] }` cached per page. The UI renders transparent, absolutely-positioned spans (pdf.js-style text layer) so native selection, copy and find work.
- [ ] Budgets: page visible ≤ 50 ms with warm cache, ≤ 120 ms cold; smooth 120 fps scrolling (tiles are plain `<img>`; text layers only for visible pages ± 1).

### 5.2 Reader layout (02A)
- [ ] Window-level toolbar (no app sidebar; reader is full-window, 64 px): traffic lights, sidebar toggle (shows app sidebar as overlay), NavArrows, title 15/700 + key accent mono + "Abernathy et al. 2020 · page 4 of 19" muted; center segmented **Paper | Highlights 14**; right: tool group [Select ↖ | **Highlight** (active, white pill) | Comment 💬 | Area ✎ (rectangular area highlight for figures/equations; saved as an image-region highlight)], zoom pill "− 110% +", primary "Cite ⌘⇧C".
- [ ] **Left: Paper note** (330): "Paper note · edited 2h ago", headline 20/700 editable ("RAG — what I take from it"), hairline, Relevance (pill select: Core reference / Supporting / Background), Used in (chips from cite scan: "Ch 2 · §2.3"), Cite as (key + copy), **Summary** (multiline, autosave), **Open questions** (checklist, add with Enter, completed items struck through `#8A8A8E`).
- [ ] **Center: PDF column** (pages 620 wide at 100%, `--sh-page`-like), floating **pager pill** "‹ 4 / 19 ›".
- [ ] **Right: Margin notes** (330): "Margin notes · page 4" + count. One card per highlight/note on the current page(s), **vertically aligned** to the highlight's y-position (resolve overlaps by pushing cards down with 12 px gap, like Google Docs comments; animate re-layout with `spring.default`). Card: 3 px colored left bar, meta "p. 4 · §2 Methods" 11 muted, text 13/19, optional cite key accent, "Used in Ch 3 · §3.1 · edited 2h ago". **Leader lines**: 1 px dashed line in the highlight color from the end of the highlighted text (dot 5 px) to the card (02A).
- [ ] **Selection pill** (glass, 36 high) appears above the selection with origin at the selection: "Highlight" + 4 color dots (yellow/green/blue/pink), divider, "Add note" (accent-soft pill), divider, "Quote in Ch 3". Shortcuts: 1–4 apply colors, N = add note, Q = quote.
- [ ] **Section note**: selecting with the Comment tool or ⌥-drag creates a blue section bracket (2 px accent bracket left of the paragraph, 02A) and a composer card in the margin: "New note · p. 4 · §2.1 Lattice-Token" header (accent), focused field with placeholder "Add a note to this section…", footer hints "@ cite · [[ link" and "⌘↩ to save" (Geist Mono 10.5).
- [ ] Highlight rendering: rects in PDF coordinates → divs over the page with `mix-blend-mode: multiply`, color at 45% alpha; hover darkens slightly; click selects (shows its card focused + pill with color change/delete/"Quote"). Section headings (§2 Methods) are detected from the PDF outline/bookmarks if present, else from font-size heuristics.
- [ ] Keyboard: ←/→ or PgUp/PgDn pages, ⌘+/⌘− zoom, ⌘0 fit width, ⌘F find in PDF (glass search bar, matches highlighted in accent outline), G to jump to page.
- [ ] Reading progress: current page and max page persisted; "page 4 of 19" updates live.

### 5.3 Highlights view (02B)
- [ ] Centered column (720): title "Highlights" 28/700, "14 from Retrieval-Grounded Generation · @abernathy2020selecting", filter row: All 14 · ● Yellow · ● Green · ● Blue · ● Pink · | · With notes, sort "By page ⌄" (By page / By date / By color).
- [ ] Grouped by page: "**Page 2** · Introduction" + count right. Items: 3 px color bar, serif quote 16/25 Libertinus, optional note 13 `--c-text-2`, optional cite keys, "Used in Ch 3 · §3.1 · edited 2h ago", right "p. 2 ↗" link (jumps to the paper page). Hovered/selected item: `#F3F4F8` card radius 12 with "Show in paper →" accent link.
- [ ] Inline edit of notes; drag a highlight into the editor (when the Write view is open in another window) inserts a quote.

### 5.4 Quote & cite actions (shared helpers, used by reader, notes, batch bar)
- `cite(key, page?)` → inserts `@key` or `@key[p. 4]` at the last cursor of the current chapter.
- `quote(highlight)` → inserts `#quote(attribution: [@key[p. 4]])[…text…]` (block if > 140 chars, else inline `"…" @key[p. 4]`) and records `used_in` on the highlight (anchor in the manuscript).
- Undo toast after every insertion; the editor scrolls to and flashes the inserted range when visible.

---

## 6. Notes (07A, 07B, `crates/notes`)

- [ ] Storage: `notes/<ulid>-<slug>.md` with TOML frontmatter (overview §5.2). Parsing with `pulldown-cmark` (for indexing/backlinks) in Rust; editing in CM6 markdown.
- [ ] **List column** (320): title "Notes" + "46 notes · 31 linked to papers", primary "+ New Note", search "Search notes ⌘F", segmented All 46 | On papers | Ideas | Supervisor. Groups: PINNED, THIS WEEK, EARLIER (date-bucketed). Item: title 13/600, relative time right, 2-line excerpt 12.5 muted, optional chip (Supervisor, Idea) or linked paper line (doc icon + paper title + key accent mono + "Ch 3" accent right). Selected item `#EAF0FD` card radius 12.
- [ ] **Editor** (07A): top-right tool group [Pin (accent when pinned) | Copy link | ⋯ (delete, move to project, export .md)]. Meta "Pinned · edited 2h ago", title 28/700 editable, meta rows (Source: paper title · Abernathy et al. 2020, p. 4 + key; Used in: "Ch 3 · §3.1, line 42" accent link), hairline, body.
- [ ] Body = CM6 **live-preview markdown** (Obsidian-like): headings rendered at size (H2 18/700), bold/italic rendered with syntax hidden off the cursor line, bullets with muted • glyph, task checkboxes (accent filled when done, text struck through), blockquotes rendered as serif 17/27 with a 3 px colored bar and an attribution line "Highlight · Abernathy et al. 2020, p. 4" + key (when the quote came from a highlight; color = highlight color), `@cite` rendered as accent text chips (hover = paper popover with "Open"), `[[Note title]]` links (autocomplete on `[[`, accent; ⌘-click opens). 15/24 body text.
- [ ] Bottom bar (glass-less, white pill with hairline + shadow, 07A): B · I · H · list · checklist · "@ cite" · "[[ link", right "● Saved" (green dot appears 400 ms after the last keystroke when the file is written).
- [ ] **LINKED FROM** footer: backlinks (other notes linking here, manuscript anchors like `03-retrieval.typ:42` in mono accent).
- [ ] **Search (07B)**: list filters live ("3 NOTES"), matched words in accent 600 in titles/excerpts, the open note shows matches highlighted and a "1 of 2 matches ⌃ ⌄" pill in the top bar; Enter/⇧Enter cycle.
- [ ] Anchors: manuscript links store text-quote selectors (overview §5.2), re-resolved when chapter text changes (exact match → fuzzy via `similar` within ±200 lines → mark "anchor lost" with a relink button).
- [ ] **All Notes** (home): cross-project notes list with project filter.

---

## 7. Citations (08A)

- [ ] Toolbar: title "Citations" + "64 cited of 128 in Library · refs.bib kept in sync", segmented All 64 | Cited | Uncited | ● Needs fix 3 (orange dot), tool group [Search | Filter | Inspector].
- [ ] Table: ☐ · # (`[14]` mono; numbering = order in the compiled bibliography from the engine's `DocumentInfo`/`FormatReferences`; "[?]" red for unknown keys) · REFERENCE (title 13/500 + key mono accent + "Corrigan et al. · ICLR 2024") · YEAR · USED IN (chips "Ch 3", red chip "Ch 3 · l. 58" for broken) · STATUS (✓ Complete green; ● Missing pages / Missing DOI orange; ● Key not found red).
- [ ] Health checks (Rust, recomputed on library/manuscript change): key not found (cited but not in library/refs.bib, with "No entry with this key. **Did you mean dagnino2023fewshot?**" accent link that fixes the manuscript), missing DOI (for article/inproceedings with no DOI and no arXiv), missing pages (inproceedings/article without pages), missing venue/year, duplicate entries (same DOI), not in library (foreign refs.bib entries). Each has a one-click fix where possible: "Fetch from Crossref" (fills fields), "Fix key", "Merge".
- [ ] Inspector: title 17/700, key, authors · venue; IN YOUR BIBLIOGRAPHY with segmented IEEE | APA rendering the formatted entry in Libertinus Serif 15/22 via engine `FormatReferences` (hanging indent, italic venue); **USED IN** list ("2.3 Retrieval-augmented models l. 18", "3 Retrieval Strategies — intro l. 7", "Note Sequence vs token retrieval · Open"), each clickable (opens editor at line); **BIBTEX** block (syntax colored: entry type purple `#B04A9B`, key accent, values default, numbers `#A35F00`) with "Copy". Buttons "Open Paper" / "Edit Entry" (sheet with form fields per entry type + raw BibTeX tab; validates).
- [ ] Batch bar: "2 selected | 🔗 Copy cite keys | **Copy BibTeX** (accent-filled pill) | ×".

---

## 8. Global search ⌘K (00F) (`crates/search`)

- [ ] Providers implementing `PaletteProvider`: **Papers** (title/authors/key/abstract; FTS + nucleo), **Highlights** (FTS on text & note; shows serif quote with yellow bar and "p. 4 · Abernathy et al. 2020"), **Notes** (title/body; excerpt with match bolded), **Manuscript** (FTS on lines of chapter files: "03-retrieval.typ · line 16 · Chapter 3" + the code line in mono with the match accent+bold), **Actions** (from Issue 1: Export PDF ⌘⇧E, Go to Citations ⌘6, New Note, Add Paper, Save Version, Settings…), **Projects**.
- [ ] Ranking: per-provider top N (Papers 3, Highlights 3, Notes 3, Manuscript 3, Actions 3) ordered by best score; exact cite-key hits jump to the top. Total count "14 results".
- [ ] Rows: icon slot 16, title 14/500 with matched terms bold, secondary line muted 12, trailing "Open ↩" on the selected row (accent) or shortcut kbd for actions. Selected row accent-soft radius 10.
- [ ] Keys: ↑↓ navigate, ↩ open, ⌘↩ open in the editor (Issue 2b: there are no editor tabs), Tab cycles scope filter (All → Papers → Highlights → Notes → Manuscript → Actions) shown as a chip in the input, Esc closes. Budget: ≤ 16 ms per keystroke (queries run on a read connection; results streamed per provider, stale queries cancelled).

---

## 9. Editor integrations (after Issue 2 is merged)

- [ ] **Cite autocomplete (03A)**: register the `@` provider in Issue 2's completion registry **using the grouped completion API from Issue 2b §B3** (`CompletionRow.group` / `CompletionResponse.groups`): priority 10, a **"From your Library"** group shown **above** Issue 2b's "References" group (refs.bib); library papers and refs.bib entries are merged by key (a key in both shows once, in the Library group). Triggered by `@` + ≥ 1 char (setting "Citation autocomplete"). Candidates: library papers (key, title, authors, venue, year, highlight count) fuzzy-matched on key/title/authors + Typst labels (`@tab:…`, `@ch:…`) from typst-ide, papers first. Row: mini page thumb (yellow line if highlights exist) 22×28, title 13/600 truncated, key accent mono 11.5, "Corrigan et al. · ICLR 2024 · 12 highlights". Footer "From your Library · 2 of 128" + "↩ cite · ⌥↩ with page · ⌘↩ quote". ⌥↩ inserts `@key[p. ]` with the cursor inside, ⌘↩ opens a highlight picker (sub-list of that paper's highlights) and inserts a quote.
- [ ] Hover on `@key` in the editor → paper popover (title, authors, first highlight, buttons Open / Show in Library).
- [ ] Quick fix "Add to refs.bib…" for unknown keys → opens the Add Paper sheet with the key prefilled (and the key preserved as the new paper's key).
- [ ] **Right pane: Notes (03B)**: header "Notes" + pop-out icon; search "Search notes… ⌘F"; tabs "This chapter 12 | All 46" (this chapter = notes linked to this file **or** about papers cited in this file). Cards: paper title 13/600, "Line 24" accent link right (anchor), key · p. 4, excerpt. The card whose anchor contains the cursor is auto-selected; selected card = accent-soft bg + 2 px accent left border, expanded: full body (rendered markdown, serif quote with green bar, bullets), actions "Insert quote ⌘↩ · Cite · Open in PDF", "Show less ⌃". Clicking "Line 24" scrolls the editor and flashes the line.
- [ ] **Notes window (03D)** (Issue 2b: no tabs exist any more): pop-out → a separate Notes window like the 03C preview window (`notes-<projectId>` label, same window lifecycle as `preview_window_*`: restored frame, closes with the project), titled "Notes · Ch 3" (list left 330, note right; header eyebrow "PAPER NOTE · LINKED TO LINE 24", title 28/700, meta, body, "OPEN QUESTION FOR PROF. WEBER" eyebrow section, actions "Insert quote at line 24 ⌘↩ · Cite · Open in PDF"; quote shows "✓ Highlight on p. 4 · matches the PDF" verification line in green-muted when the quote text matches the highlight).
- [ ] **Right pane: Paper**: compact reader (PDF column + margin notes, no left panel) for the paper cited nearest the cursor, or the last opened paper.
- [ ] "Cite in Chapter N" buttons everywhere use Issue 2's `insertAtLastCursor(chapterFile, text)`.

---

## 10. Settings panes
- [ ] **Citations**: default citation style for new projects, cite key pattern (with live example), "Citation autocomplete" toggle ("Trigger on @ — suggests papers from your library as you type"), "Show cite key under paper titles" toggle (e.g. `@abernathy2020selecting` in the library, notes and reader), "Keep refs.bib in sync" (always on; informational).
- [ ] **Library & PDFs**: "Fetch open-access PDFs automatically", metadata sources (Crossref, arXiv, Semantic Scholar toggles), Unpaywall email (optional; explains why), "Import from Zotero…", "Rebuild search index", PDF cache size + Clear.

---

## 11. Demo seed additions
- [ ] 128 papers in the Master's thesis (the 10+ named in the designs with exact titles/keys/authors/venues/years and progress values; the rest generated plausibly in the RAG domain), 1,412 highlights distributed realistically, 4 collections with counts 34/21/52/17, 46 notes (including all titled ones in 07A/03D), reading states matching 01D, citation statuses matching 08A (including `@dagnino2023fewshots` broken in Ch 3 l. 58). PDFs: generated placeholders with fictional metadata.

---

## 12. Acceptance criteria
- [ ] Drag 3 arXiv PDFs → rows appear instantly as "Fetching metadata…", resolve to full metadata with correct keys (e.g. `dunsmore2023external`) and NEW badge within ~2 s online.
- [ ] Paste `https://arxiv.org/abs/9912.11370` in 01C → "✓ Found on arXiv", PDF found (open access), Add → appears in library + refs.bib + To Read queue.
- [ ] Zotero import of a real library (test with a sample `zotero.sqlite` fixture) imports items, PDFs, collections and Better BibTeX keys.
- [ ] Reader: smooth 120 fps scroll on a 40-page paper; selecting text shows the selection pill; highlight in 4 colors; notes align in the margin with dashed leaders; Quote in Ch 3 inserts a correct Typst quote with page; Highlights view groups and filters correctly.
- [ ] Notes: live-preview markdown editing, @cite chips, [[links]] with backlinks, pin, search with match navigation; anchors survive editing above the anchored line.
- [ ] Cite autocomplete (03A) appears ≤ 30 ms after typing `@asa`, ⌥↩/⌘↩ variants work.
- [ ] Citations view statuses match the seeded scenario; "Did you mean" fixes the manuscript; IEEE/APA rendering matches Typst's own bibliography output.
- [ ] ⌘K finds "granularity" across papers, highlights, notes and manuscript within one frame per keystroke (≤ 16 ms on reference project; report numbers).
- [ ] refs.bib round-trip: manual edit in refs.bib (e.g. add pages) flows into the library; library edit flows into refs.bib; foreign entries preserved byte-for-byte.
- [ ] Screens 01A–01E, 02A, 02B, 03B, 03D, 07A, 07B, 08A, 00F match Paper (`.context/screens/issue-3/`).
- [ ] Tests: cite key generation table (all design keys + edge cases), DOI/arXiv regexes, resolver parsing (recorded fixtures, no live network in CI), bib sync merge, anchor re-resolution, Zotero mapping (fixture DB), FTS queries, highlight geometry conversions.

## 13. Risks & notes
- PDFium thread-safety: one owner thread; never call from multiple threads.
- Crossref/Semantic Scholar rate limits: serialize per host (max 2 concurrent), respect `Retry-After`, cache responses in `cache/http` for 30 days.
- Text layers of scanned PDFs are empty: show an inline hint "This PDF has no text layer. Highlights are area-only." (OCR is out of scope).
- Ligatures/hyphenation in PDF text: normalize (ﬁ→fi, join hyphenated line breaks) for search and quotes.
