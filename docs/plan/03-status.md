# Issue 3: status

Each slice keeps its own section current (3–8 lines at the top: done · in progress · next · blockers ·
contract changes) and commits it with its work on `issue-3/<slice>` (pushed to origin). The lead merges them.
Brief: `docs/plan/03-agent-brief.md`.

## Lead log
- Lead branch: `bangkok/worktree-not-accessible`
- **Integration pass (2026-11-17/18)**:
  - 08A counts: `CitationCounts.cited` = numbered refs (64; the broken key is not one), `needs_fix` = issues on cited
    entries / broken keys (3; the uncited foreign `hollister2023tutorial` keeps its "Not in library" status but isn't counted).
    Sidebar + subtitle now "64 cited of 128". "All 130" stays = every row (128 papers + `hollister2023tutorial` + the broken
    key); the design's "All 64" contradicts the Uncited filter and "refs.bib holds all papers" (difference kept).
  - 00F granularity highlight NOT moved to p. 4: 02A shows page 4 with exactly 3 highlights / "Margin notes · 3",
    so a 4th highlight there breaks 02A. Kept on 0-based page 4 ("p. 5"), listed as a Paper difference.
  - Flaky `refs_bib_round_trip_through_services`: sleeps replaced by `library_index::flush_bib` (waits for the
    debounced write; refs.bib syncs are now serialized by a lock).
  - `cite.insert`, `library.add-paper`, `library.import-zotero` in `ActionId` (+ shortcuts); casts removed.
  - Cite-key rename rewrites `@old` in note bodies and moves paper notes (`services::notes::rename_cite`; test).
  - 08A deep link waits 1.2 s for the checkbox fill (400 ms captured it unchecked).
  - Smoke + `--scenario=compile-error` PASS on a fresh demo dir. Snapshots of all Issue 3 + 2/2b codes in
    `.context/screens/issue-3/` looked at; batch runs under load can catch 03A/03C/03G/03I mid-scroll or before the
    completion opens (single re-runs are correct). No LATER(issue-3) markers left. Overview §6.2 updated.
  - Flaky (pre-existing, 2b) `frontmatter::tests::markers_with_duplicate_values_and_part_pages`: flush the session
    before `compile_now` (failed 2/3 under load, 5/5 green after).
  - Checks green: fmt, clippy -D warnings, `cargo test --workspace`, UI typecheck/test (465)/lint (0 errors),
    `cargo bindings` no diff. Not measurable headless: reader 120 fps scroll (manual check).
  - **Issue 3 DONE** — PR opened against `main`.
- 2026-11-14: contracts committed (crate APIs, IPC stubs + events, migrations 0002–0004, settings, research
  actions, bindings). Gated Paper artboards (11P, 00G, 00H, 01F, 01G, 01H, 03H, 03I, 08B): **in design, not
  approved yet** — don't build them until this line says approved.
- 2026-11-14: gated artboards designed in Paper (ids in the brief's Paper section are by name; 11P `Y1J-0`, 00G
  `Y46-0`, 00H `YKG-0`, 01F `YV8-0`, 01G `Z8H-0`, 01H `ZMD-0`, 03H `ZXI-0`, 03I `10CR-0`, 08B `10P5-0`); sent to
  the owner for review. Wave 1 launched: `pdf`, `library`, `notes`, `seed`. Next waves: `import`, `search`,
  `library-ui`, `reader-ui`; then `notes-ui`, `cite-ui`.
- 2026-11-15 handoff (account switch): all slice work committed + pushed. `origin/issue-3/pdf` 1123886,
  `origin/issue-3/library` 8b66b9a, `origin/issue-3/notes` 60e6ff3 (last commit of each = "uncommitted work saved
  at handoff", may not compile: fix that first). `seed`: not started (no branch on origin yet).
  **How to resume on any account:** if the original agents are reachable, message them to continue. Otherwise start
  one agent per slice with: "You are the `<slice>` slice agent for Issue 3. Follow `docs/plan/03-agent-brief.md` on
  `origin/bangkok/worktree-not-accessible`. Resume: `git fetch origin && git checkout -B issue-3/<slice>
  origin/issue-3/<slice>` (seed: from the lead branch), read your section below, continue. Commit + push at least
  every 15 minutes." Owner review of the 9 gated artboards is still pending.
- 2026-11-15: **owner APPROVED all 9 gated artboards** (11P, 00G, 00H, 01F, 01G, 01H, 03H, 03I, 08B) with these
  decisions: (1) "+ Add Paper" on All Papers opens the Add Paper sheet with a project picker, preselected to the
  last opened project; (2) Library empty state keeps the toolbar "+ Add Paper"; (3) 00H All Notes shows the
  All / On papers / Ideas / Supervisor segmented filter below the project filter (Paper updated); (4) Zotero import
  button shows the real count of the selected collections (Paper updated); (5) 11P keeps the option meta lines and
  the "Detected" pill. In 03H the PDF page scales to the pane width (the narrower editor in Paper is a Paper limit).

- 2026-11-15: Paper corrections done (00H filter, 01F "Import 202 papers"). `notes` slice DONE (origin/issue-3/notes 3c1ef82, not yet merged into lead). `notes-ui` launched.

- 2026-11-15: `pdf` slice DONE and merged into the lead branch (47e982b). `reader-ui` launched.

- 2026-11-16: `seed` slice DONE and merged into the lead branch. `library-ui` launched.

- 2026-11-16: `library` (af3b219) and `notes` DONE and merged into the lead branch. Follow-ups: `services::library::tests::refs_bib_round_trip_through_services` is timing-flaky under load (sleep 450 ms vs 300 ms debounce) → replace the sleep with polling/flush; key rename must also rewrite `@old` in note bodies (notes ↔ library hook); Fetch from Crossref waits on `import`. Launching `import` and `search`.

- 2026-11-16: `notes-ui` DONE and merged (ade1a6f). Lead noticed in 07A/03B snapshots: sidebar counts for Library (128), Reading (3), Citations (64) are missing → `library-ui` sets them via `setProjectNav({ counts })` (or whoever owns the nav counts). `cite-ui` launched.

- 2026-11-17: `reader-ui` DONE and merged (ee425c9). Follow-up: add `cite.insert` to the shell `ActionId` list (registered with a cast); cold sharp-tile page 140 ms median in a dev build (low-res at 30 ms).

- 2026-11-17: `import` DONE and merged (eaf9d1b). `ScannedCollection.items` added (01F real count). Live: 1 new arXiv PDF resolved in 925 ms; 01C arXiv lookup 2.5 s cold.

- 2026-11-17: `search` DONE and merged (e7b1961). ⌘K worst keystroke 6.6–10.8 ms (budget 16). Follow-up: seed highlight page for the 00F granularity quote should be 0-based 3 (shows p. 5, design p. 4).

- 2026-11-17: `cite-ui` DONE and merged (b2f5f14). `@asa` 0.47 ms median. Decision: Add Paper prefill goes through `takeAddPaperPrefill()` from `~/features/research`; `library-ui` drops its own unknown-key handler.

## pdf
- Done (ready to merge): `crates/pdf` (PDFium owner thread, priority queue: visible first, far pages demoted,
  `cancel`; timeouts + caught panics; tiles/low/thumb/region PNG; text layer; `info` = info dict + XMP + DOI/arXiv
  + largest-font title + outline (bookmarks, else heading heuristic); `full_text` with ligature/hyphen joins; `find`;
  `cache::{MemoryLru, DiskCache}`), `services/reader.rs` (open/text_layer/find/section_at, tile caches mem 256 +
  disk `<data>/cache/tiles` LRU by `pdf_cache_limit_mb`), `twpdf://`, `twthumb://paper` (twthumb now async),
  `scripts/fetch-pdfium.sh` (chromium/8125, sha256-pinned, stripped 5.7 MB), bundle `macOS.frameworks`, CI fetch step.
- Perf (RAG 9912.10000, page 2 = low.png + 12 tiles at scale 2.03, criterion `cargo bench -p pdf`): cold 46 ms
  (budget 120), warm disk 0.56 ms / memory 0.5 µs (budget 50); cold text layer 9 ms; `info` 61 ms.
- For other slices: run `scripts/fetch-pdfium.sh` once per worktree (or `TW_PDFIUM_LIB=<dylib>`); without it every
  PDF call returns "PDF engine not available" and PDFium tests skip. Import: `services::reader::ensure_thumbnail(state,
  pdf, sha16)` after storing a PDF; `pdf::hash_file`, `PdfEngine::{info, validate, full_text}`. Settings pane:
  `services::reader::{cache_size, clear_cache, set_cache_limit_mb}`. Reader UI: tiles 404 on bad/out-of-range URLs.
- Additive API: `PdfEngine::cancel`, `pdf::{normalize_text, join_lines, is_sha16, find_library, text, layout, xmp,
  MIN_SCALE, MAX_SCALE}`. Contract changes: none (no IPC/DTO changes; bindings unchanged).

## library
- Status: **core ready for consumers** — every library/citations command works on the seeded world
  (`origin/issue-3/seed` and the lead branch with `pdf` merged in). `cargo test -p library -p store -p typst-tools`
  and all `cargo test -p app` green (83), clippy clean. No IPC contract changes; bindings unchanged.
- Seeded-world evidence (`services/library_tests.rs`): 128 papers / 1,412 highlights / 64 cited / collections
  17·21·34·52; 01D 3 in progress + 17 Up next in seed order; 08A 64 numbered refs, `@dagnino2023fewshots` = Key not
  found at Ch 3 l. 58 with "Did you mean dagnino2023fewshot" → FixKey rewrites the manuscript; All Papers = 312 unique.
- Done: every command in `commands/{library,citations}.rs` is implemented (`services/library.rs` +
  `library_{index,cites,citations}.rs`); `store::library` index (papers/highlights/collections + FTS5, prefix
  indexes, rowid-linked FTS rows), 01E search (scopes, title/author ranges, highlight snippet line), All Papers
  (`project_id: None`, one row per unique cite key, PROJECT = first project) + 00B counts (`library_count_all`; All Notes counts the `notes` table),
  watcher hook in `services::projects::watch` (papers/refs.bib/thesis.toml/.typ), refs.bib written 300 ms after
  changes, cited-in scan (open buffers win over disk; per-file hash cache), full text via `pdf::full_text`
  cached in `.thesis/cache/text/<sha>.txt.zst`. Diagnostics "Add to refs.bib…" uses `FixAction::AddReference`
  once refs.bib is managed.
- APIs for other slices: `import` → `LibraryService::add_paper_with(paper, pdf, &settings.citations.citekey_pattern)`
  then `services::library::papers_added(state, project_id, keys)` (index + NEW badge + refs.bib + `added` event);
  BibTeX → `library::bib::papers_from_bibtex(text, now)`; `LibraryPage.importing` is left 0 for import to fill.
  `search` → FTS tables `fts_papers`/`fts_highlights` (rowid = `papers.rowid`/`highlights.rowid`),
  `store::library::{search_tokens, fts_query, match_ranges, snippet}`. `notes` → `library::service::replace_cite_mentions`
  for renames in note bodies (renames don't touch notes yet: notes slice, please hook `library://changed`
  kind `updated` with [old, new] keys, or ask me to call yours).
- Semantics: Up next = unread papers of the queue collection (seed: put To Read papers in state unread);
  Citations numbering = first-use order in document order (= IEEE); `UsageDto.label` is "Ch 2 · §2.3" in
  `library_paper`/highlights and "2.3 Retrieval-augmented models" in `citations_detail`.
- Decision (italics): no protocol bump; engine v3 `FormatReferences` text + italic runs located from the venue
  (or book/thesis title); local IEEE/APA rendering when no engine runs.
- Open: `citations_fix(FetchCrossref)` returns an error until `import` lands its Crossref resolver
  (`LATER(issue-3)` in `library_citations.rs`). Perf: library search 128 papers ≤ 2.2 ms/keystroke (release),
  10k synthetic papers 22–80 ms when ~95 % of rows match (1–2 letter queries), ≤ 25 ms for selective queries.

## import
- Status: **DONE** (branch `issue-3/import`). Live (§12, `live_acceptance`, ignored test): 3 real arXiv PDFs dropped →
  925 ms (toolwright → `dunsmore2023external` resolved via arXiv; Dune/Compass = duplicates of the seed by arXiv id);
  01C `https://arxiv.org/abs/9912.11370` → Found on arXiv + OA PDF (download + thumbnail) in 2.5 s cold. Tests: `cargo test -p library import::`
  (41: resolver parsing on recorded `fixtures/http/**`, DOI/arXiv/paste regexes, title match ≥ 0.92 + first author,
  HTTP retries/Retry-After/2-per-host/cache, Zotero fixture DB `fixtures/zotero/*.sql`, BibTeX `file=`, pipeline dedupe/OA
  download/offline) + `cargo test -p app services::import` (7, wiremock, no live network). Clippy clean.
- Done: `library::import::{http, crossref, arxiv, semantic_scholar, unpaywall, resolve, meta, parse, bibtex_file, zotero,
  pipeline}`; `services/import.rs`: pool of 4, `import://progress` coalesced (≤ 1 / 16 ms / batch, `finished` + summary
  "Imported 2 papers · 1 duplicate"), offline rows stay "Fetching" 10 s then `offline` "Offline · will retry", retried
  every 30 s / on `import_retry`; 01C lookup cached per (project, query) incl. downloaded OA PDF + thumbnail
  (`twthumb://paper/<project>/<sha>` pre-rendered); `import_add` writes at once (OA PDF attached in background if the
  lookup's download wasn't done → `pending`); Zotero/BibTeX/folder runs; staged onboarding (`import_run(None)` →
  `settings.onboarding.library_import`, run by the hook in `services::projects::create`); `LibraryPage.importing` filled
  (one line in `services::library::list`); "Fetch from Crossref" wired (`services::import::fetch_crossref`, LATER removed).
- Contract change (additive): `ScannedCollection.items: Vec<u32>` (scan-local item indices, so 01F counts the union of
  selected collections; sub-collection names are indented 2 spaces/level). Bindings regenerated.
- For UI slices: pending rows come only from `import://progress` / `ImportBatch.items` (not in `LibraryPage.rows`); a row
  turns into a library row when `state = done` (+ `library://changed` `added`). Zotero collection ids are strings of
  Zotero's ids. Offline PDFs are not written until metadata resolves (row stays pending).

## notes
- Status: **done** (backend), merged `issue-3/library` @ 6885a80 (paper lookup via `LibraryService::paper`, short
  label via `library::dto::authors_etal`). Tests: notes 20, store notes 2, app notes 10; clippy clean. Perf (200
  notes, debug): cold sync 53 ms, warm `notes_list` 7 ms, search 16 ms.
- Done: `notes` crate (`model` parse/`to_text` round-trip, `markdown::analyze` via pulldown-cmark: excerpt/plain/
  `[[links]]`/`@cites`/quotes, `anchor` exact → fuzzy (`similar`, whole selector, ±200 lines) → lost + "Ch 3 · §3.1"
  labels, `list` buckets/filters/UTF-16 match ranges/search excerpts); `store::notes` (0003 adds `highlight`, `body`,
  `plain`, `cites_json`; `Store::notes_search` = FTS5 prefix query for ⌘K); `services::notes` (all commands; index
  synced from `notes/*.md` by size+mtime on every read; title rename rewrites `[[links]]` + file slug; delete →
  Trash + in-memory undo stash; move drops manuscript anchors); watcher hook in `services::projects::watch`
  (`notes/` → resync + `notes://changed`; saved `.typ` → drifted anchors rewritten); Notes window in `window.rs`.
- For `notes-ui`: window URL is `#notes-window=<projectId>` **plus `&note=<noteId>`** when opened for a note (also
  `window://notes {open, note_id}` when already open). `write_close` from a `notes-*` window is a no-op. Pin does not
  bump `updated`; `note_save` emits `notes://changed` (compare `updated` to ignore your own echo). Export = `# Title`
  + body. `relink` with `index == links.len()` adds a link. Paper title/short label read from
  `library/papers/<key>.toml` directly. No contract (IPC/DTO) changes; bindings unchanged.

## search
- Status: **done** (branch `issue-3/search`, lead merged incl. reader-ui). Backend: `store::search` (migration 0004:
  `fts_manuscript` + trigram + `manuscript_files` rowid ranges; Papers/Highlights/Notes/Manuscript queries with
  char-index matches; `Latest` = newest-query-wins per section, SQLite interrupt → `Cancelled`),
  `search::{search_limited, merge}`, `services::search` (indexes prepared once per project and session — library
  reconcile, notes sync, manuscript lines — warmed when ⌘K opens; watcher hook re-indexes changed `.typ`;
  `scope = Some(s)` → top 50 of one section, `None` → top 3 each merged; exact cite key first).
- UI (`ui/src/features/palette/**`): one `palette_search` per section while typing (rows stream in per provider,
  stale/cancelled responses dropped), Tab scope = backend scope, research rows (`research.tsx`), ↩ paper → reader,
  highlight → reader at page (`features/reader/api`), note → Notes view (selection preset), line → editor (flash);
  ⌘↩ = Manuscript with the Paper/Notes pane. 00F deep link = "granularity"; snapshot `.context/screens/issue-3/00F.png`.
- Perf (dev profile, seeded Master's, every prefix of "granularity" + 5 queries, 2 rounds): worst keystroke 6.6–10.8 ms
  merged, 3.7 ms per section (budget 16 ms; test `keystroke_budget_on_the_demo_project`).
- Contract changes (additive): `PaletteExtra::Paper { citekey, text, matches }`, `PaletteExtra::Quote.page`;
  UI `RunOptions.newTab` → `inEditor`; Projects section order 10 → 60 (00F order).
- Remaining 00F differences: "All" shows top 3 per section (design shows 2/1/1/1/2, so the list scrolls);
  15 vs 14 results; first note is "Chunk granularity in Dune" (title hit) vs "Sequence vs. token retrieval";
  highlight reads "p. 5" — the seed stores that highlight at 0-based page 4 (design says p. 4 → seed should use 3).

## seed
- Done (2026-11-15): `fixtures/demo/research/` seeds Master's 128 papers / 1,412 highlights / 46 notes /
  collections 34·21·52·17 / 3 in progress + 17 queued (01D) / 64 cited (08A, needs-fix: memoria pages, ashcombe DOI,
  `@dagnino2023fewshots` Ch 3 l. 58) + Seminar/Bachelor/Workshop libraries (312 unique papers, 97 notes). Placeholder
  PDFs put highlight text exactly under `rects`; everything is generated locally.
- For consumers: `tw_demo::research::{library_for, masters::{CITED, QUEUE}}`, `tw_demo::BROKEN_CITE_KEY`.
  Highlight `text` is the clean PDF substring (UI adds the leading "…" when it starts mid-sentence). refs.bib is
  rendered by the seed (`research/bib.rs`); the library slice may re-normalize it.
- Seed-coupled assertions updated in app tests (files_tests: 129 refs, dirs + library/notes, ICLR venue; smoke + files_tests asai = 4;
  journal test skips the broken key). Ch 2 rewritten (lewis at §2.3 l. 18), Ch 4 got setup text + baselines table.

## library-ui
- Done (2026-11-17, lead incl. import + cite-ui merged): `ui/src/features/library/**`: 01A (virtualized table, sort headers,
  click/⌘/⇧/arrows/⌘A selection, Space = Quick Look of the PDF, Enter = reader, ⌫ = remove + undo toast, batch bar Cite /
  Add to collection / Export BibTeX, inspector with Highlights or BibTeX for fresh papers), 01B (Tauri file-drag overlay,
  pending rows from `import://progress`, "N importing"), ⌘V paste (DOI/arXiv/BibTeX/file URLs), 01C sheet (250 ms lookup,
  per-query cache, key pencil + validation, collection, To Read, footer links, ⌘↩; project picker from All Papers),
  01E (live search, scope chips, match marks, highlight line), 01F (union of `ScannedCollection.items`), 01G grid, 01H,
  00G (`home:all-papers`, PROJECT column, Add to project…), sidebar COLLECTIONS (live counts, row drag + absorb, context
  menu rename/recolor/delete, hover "+"), Library/Reading/Citations counts, `params.paper` selects the paper,
  `library.add-paper` reads `takeAddPaperPrefill()` and keeps the prefilled cite key.
- Shell additions (additive): `projectNav.dropTarget`, `projectNavHandlers.onCollectionMenu/onNewCollection`,
  `SidebarSection.action`, `CollectionRow` id/dropTarget/onContextMenu, library tokens in `tokens.css`. No IPC changes.
- Deep links 01A 01B 01C 01E 01F 01G 01H 00G; snapshots in `.context/screens/issue-3/`.

## reader-ui
- Done (lead branch with library/notes/seed/pdf merged in; typecheck/lint 0 errors/`pnpm test` green):
  `features/reader/**` = 02A reader (full-window `layoutFor("reader") = "bare"`, 64 px toolbar, paper note panel,
  PDF column from `twpdf://` tiles + low-res placeholder + text layer for visible ± 1, highlights multiply, glass
  selection pill 1–4/N/Q/⌫, Area tool, Comment / ⌥-drag section composer, margin notes with push-down + dashed
  leaders, ⌘F find bar, G go-to-page, ←/→, ⌘+/⌘−/⌘0, Cite ⌘⇧C, sidebar overlay), 02B Highlights view, 03H Paper
  pane (`registerRightPane("paper")`, paper cited nearest the cursor, fit width); `features/reading/**` = 01D queue
  (drag reorder 1:1 + `spring.momentum`, ⌥↑/↓, inspector) + `useReadingTime` (60 s flush). `openPaper()` API in
  `~/features/reader`. Deep links 01D, 02A, 02A-flow (pill + composer), 02A-perf, 02B, 03H.
- Shared edits: `shell/router.ts` layoutFor, reader tokens in `tokens.css`, `design/icons/reader.tsx`, `main.tsx`.
- Contract changes: none. `cite.insert` is registered via a cast (`ActionId` union lacks it; native menu sends it).

## notes-ui
- Status: **done**, merged `issue-3/seed` + lead @ 33601b8 (library + notes). All screens built:
  07A, 07B, 03B, 03D, 00H (deep links + snapshots in `.context/screens/issue-3/`; `.context/snap-notes.sh` = env).
- Code: `ui/src/features/notes/**` (list `NotesList`, editor `NoteEditor` + `NoteBody` (CM6 markdown +
  `editor/livePreview.ts`), `session.ts` (400 ms save, echo vs external edit), `NotesPane` (03B), `NotesWindow`
  (03D, booted in `main.tsx` from `#notes-window=<pid>&note=<id>`), `window.ts` (cursor forwarding while the window is
  open, `window://notes`), `navCount.ts` (sidebar "Notes 46")). Tests: `features/notes/__tests__` (20).
- Shared edits (additive): `ActionId` `"note.new"` (+ ⌥⌘N keymap); router `registerView("home:all-notes" |
  "home:all-papers", C)` (library-ui can use `home:all-papers`); `SegmentOption.count` (07A "All 46");
  icons `design/icons/notes.tsx`; tokens `--c-search-clear`, `--c-format-bar-bg`, `--sh-format-bar`, `--sh-field-ring`;
  deps `@codemirror/lang-markdown`, `@lezer/markdown`. No IPC/DTO changes.
- Decisions: H4+ headings render as eyebrows (03D "OPEN QUESTION FOR PROF. WEBER"); 03B expanded card is read-only;
  "Show in Library" on a cite hover navigates `project:library` with `params.paper = <key>` (library-ui may honour it);
  "Open in PDF" opens the reader route (no page param in the Route type).
- Perf: live-preview decorations 2.6 ms per keystroke on a 1,800-line / 29 kB note (jsdom, state only).
- Remaining Paper differences (data/seed or by design): Source row shows the full paper title (Paper abbreviates);
  seed bodies have no *adaptive* / **when** emphasis and no curly quotes; "4d" vs "5d" (frozen date); 03D window list
  can't show "cited l. 9" (no chapter text in the window); 03D traffic lights are native (blank slot in the PNG).

## cite-ui
- Status: **done** (branch `issue-3/cite-ui`, lead + `import` merged). Screens 08A, 08B, 03I, 11P, 10A-citations,
  10A-library (deep links + `.context/screens/issue-3/`, env `.context/snap-cite.sh`). UI tests 448 green (citations
  model 10, library provider 9), lint 0 errors, clippy clean, app/store/library tests green.
- Code: `ui/src/features/citations/**` (08A view, inspector, 08B sheet, fixes, store + sidebar "Citations N"),
  `write/intel/{library.tsx,citeKey.ts,completion/libraryProvider.ts}` (03I provider p10 "From your Library",
  ⌥↩ `@key[p. |]` snippet, ⌘↩ highlight picker → `quoteText` + `used_in`, `@key` paper hover replaces typst-ide's for
  library keys, "Add to refs.bib…" handler), `research/{paperPopover,addPaperRequest}.ts` (popover shared with notes),
  settings `panes/{Citations,Library}.tsx` (Editor pane citation rows live), onboarding `steps/BringYourPapers*` (11P).
- Perf: library `@asa` 0.47 ms median on 128 candidates, 21 ms on 10k (jsdom; cached `cite_candidates`, prefetched on mount).
- Contract changes (additive): `CiteCandidate.reading`; commands `pdf_cache_info`, `pdf_cache_clear`,
  `library_rebuild_index(project_id?)` (`commands/research_settings.rs`); `settings_update` applies `pdf_cache_limit_mb`;
  `CompletionProvider.onAlternative` (seams); alternatives with `${}` apply as snippets. Segmented variants `sheet`/`mini`,
  tokens `--c-error*`, `--c-warning-dot`, `--c-code-block`, `--c-bib-*`, icons `design/icons/citations.tsx`.
- For lead / `library-ui` (not merged yet): both slices call `setAddReferenceHandler` (last import wins; both open the
  sheet). Please have the `library.add-paper` action read `takeAddPaperPrefill()` from `~/features/research`
  (`{ projectId?, query?, citekey? }`) so the 08A inspector / quick fix keep the unknown key as the new paper's key, and
  drop library-ui's own handler (or make `~/features/research#openAddPaper` call library-ui's `openAddPaper`).
- Remaining Paper differences (seed/engine): numbering/order follows the compiled bibliography (seed ≠ Paper's [2]/[6]);
  IEEE text from the engine (DOI/URL appended, "P. Abernathy et al." vs "D. Abernathy, S. Ferraro, D. Hargrove, et al."); 03I lists
  3 asai papers (seed adds `grimshaw2023lowresource`); 11P traffic lights native.
