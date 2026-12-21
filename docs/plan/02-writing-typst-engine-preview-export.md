# Issue 2: Writing: Editor, Live Preview, Front Matter & Export

> Read `00-overview.md` first. Requires Issue 1 merged.
> This is the heart of the product: a Typst editor that feels instant, a preview that updates while you type without ever flashing, friendly errors with one-click fixes, a form-based title page/front-matter editor that stays in sync with Typst code, and a polished export flow.

**Artboards in scope:** 03A Write · 03C Write: Preview tab · 03E Write: Compile error · 04A Title & Front Matter · 06A Export Sheet · 09A Export · 09B Export: Done · 10A Settings › **Editor** pane (fully designed) and **Export** pane.
**Not in scope:** cite autocomplete from the library (Issue 3; Issue 2 provides the completion *framework* and Typst-native completions), Notes pane 03B/03D (Issue 3), version numbers / milestones / diff presets (Issue 4 hooks are defined here).

---

## 1. Typst engine: complete protocol (`crates/engine-protocol`, `crates/typst-engine`, `crates/engine-host`)

### 1.1 Protocol v1 (extend Issue 1's v0; bump nothing, v0 was internal)

```rust
enum Request {
  Open { root: PathBuf, main: PathBuf, inputs: BTreeMap<String,String>, font_dirs: Vec<PathBuf>,
         package_dirs: PackageDirs, local_packages: Vec<(String, PathBuf)> /* @tw/<id>:<ver> */ },
  Update { path: PathBuf, rev: u64, edits: Vec<TextEdit /* utf-16 or byte range; pick BYTE and convert in host */> },
  SetFile { path: PathBuf, rev: u64, content: String },   // full replace (open, external change)
  RemoveFile { path: PathBuf },
  SetInputs { inputs: BTreeMap<String,String> },
  Compile { rev: u64 },
  Viewport { pages: Vec<usize> },                          // pages near viewport → pre-render priority
  RenderPages { pages: Vec<usize>, format: Svg | Png { scale: f32 } },
  JumpFromClick { page: usize, x_pt: f64, y_pt: f64 },     // → SourceLocation | Url | Position
  JumpFromCursor { path: PathBuf, offset: usize },         // → Vec<PagePosition>
  Autocomplete { path: PathBuf, offset: usize, explicit: bool },
  Tooltip { path: PathBuf, offset: usize },
  Definition { path: PathBuf, offset: usize },
  DocumentInfo,                                            // outline (headings w/ page+span), labels, cited keys, figures, stats
  FormatReferences { bib_paths: Vec<PathBuf>, keys: Vec<String>, style: String, locale: String }, // Issue 3 uses
  ExportPdf { out: PathBuf, standard: Option<PdfStandard>, pages: Option<PageRanges>, inputs: BTreeMap<String,String>, ident: String },
  ExportSvg/Png { … },                                      // thumbnails, previews
  Shutdown,
}
enum Response {
  Compiled { rev, duration_ms, status: Ok|Errors, diagnostics: Vec<Diag>, pages: Vec<PageMeta{ index, hash: u128, w_pt, h_pt }> },
  Rendered { page, hash, bytes /* svg or png */ }, …
}
struct Diag { severity, message, hints: Vec<String>, span: Option<SourceRange{ path, start, end, line, col }>, trace: Vec<…> }
```

### 1.2 Engine internals
- [ ] `World` with an **in-memory overlay** of open buffers on top of the file system; `Source::edit()` for incremental reparsing (keeps `comemo` caches warm). `comemo::evict(10)` after each compile.
- [ ] Compile on a dedicated thread. Host-side coalescing: at most one compile in flight + one pending (latest rev wins). Compile results with a stale rev are discarded by the UI.
- [ ] After a compile, compute per-page hashes (hash the `Frame`), keep the last **successful** `PagedDocument` for rendering/jumps even if the newest compile fails (03E "Showing last successful build").
- [ ] Rendering: `typst-svg` per page (glyph dedup on), cached by hash in an engine-side LRU (64 pages). Pages listed in the last `Viewport` (± 2) are rendered eagerly right after compile; others lazily on request. Fallback to PNG via `typst-render` when an SVG exceeds 4 MB.
- [ ] `DocumentInfo` via `typst::introspection` queries: headings (level, text, page, span), labels, figures (kind, number, caption, page), cited keys (from `cite` elements in the compiled document), page count, and a body word count (text content of the document excluding front-matter pages, which templates mark with a `<tw-front-matter-end>` label).
- [ ] Fonts: components font dir only (+ system fonts when Settings › Editor › "Use system fonts" is on). Font list is exposed for the Front Matter "Body font" select.
- [ ] Packages: `@preview/*` downloaded into `components/packages` via `typst-kit` with progress → `engine://package-progress` (status bar shows "Downloading package cetz 0.3…"). `@tw/*` mapped to installed templates.
- [ ] Performance: engine built with `opt-level=3`, LTO, `panic=abort`; use `mimalloc` as global allocator in the engine.
- [ ] Bench `cargo bench -p typst-engine`: warm incremental compile of `fixtures/demo` after a one-character edit in chapter 3: **p50 ≤ 40 ms**.

### 1.3 Engine host (`crates/engine-host`) & document store (`crates/app`)
- [ ] `DocumentStore` in Rust owns the authoritative text of every open file (rope via `ropey`), applies edits from the UI, forwards them to the engine, and writes to disk **debounced 500 ms** with atomic writes (also on blur, file switch, quit). Never loses data: a crash-safe journal `.thesis/journal/<file>.log` of pending edits is replayed on next start if the last write didn't complete.
- [ ] External changes (`fs://changed`) for an open file: if the buffer is clean → reload silently (preserve cursor/scroll via diff-based mapping); if dirty → keep the buffer and show an inline bar "This file changed on disk · Reload · Keep mine".
- [ ] Compile scheduling: setting **Live preview** = `Every keystroke` (compile on each edit batch, coalesced per animation frame) or `After 400 ms pause` (default per design).

---

## 2. Editor (`ui/src/features/write`)

### 2.1 CodeMirror 6 setup
- [ ] Lazy-loaded chunk. Extensions: line numbers (gutter 44 px, 12/22 `#C7C7CC`, current line number accent), active line bg `#F3F6FD`, caret 2 px accent with height 18 and `border-radius 1px`, selection `#2F6BEB29`, JetBrains Mono 13/22 (configurable), soft wrap (setting), history, bracket matching, close brackets, indent on input, multiple selections, search panel (custom glass styling, ⌘F), folding by headings/blocks, rectangular selection with ⌥-drag.
- [ ] **Highlighting** via `crates/typst-syntax-wasm`: exports `parse(text) -> handle`, `edit(handle, from, to, insert)`, `highlight(handle, from, to) -> Uint32Array [start, end, tag]*`, `fold_ranges`, `outline`. A CM6 `ViewPlugin` requests highlights for the visible range only, re-using the incremental tree. Tag → color mapping in overview §7.1 (headings bold, `#import/#figure/#let` keyword `#B04A9B`, strings and numbers `#A35F00`, labels `<…>` `#2E8A7A`, refs/cites `@…` accent, comments `#8A8A8E`, math in `--c-text` with `$` delimiters `#A35F00`).
- [ ] Edits are sent to Rust as compact change sets once per animation frame (`engine_edit { file, rev, changes }`). The editor **never waits** for IPC.
- [ ] Completion framework: CM6 `autocompletion` with a custom renderer in the **glass popover** style (03A: 404 px wide, rows with 22×28 mini-page thumb or kind icon, title 13/600, subtitle mono accent, meta 11 muted, selected row `#EAF0FD` radius 9, footer with source + key hints in Geist Mono). Providers:
  - `typst-ide` completions (functions, params, labels for `@`, fonts, packages): Issue 2.
  - `library` provider for `@` citations: **Issue 3 registers it** via `registerCompletionProvider({ trigger: "@", priority: 10, … })`. Design the registry now.
  - Footer key hints come from the active provider (e.g. "↩ cite · ⌥↩ with page · ⌘↩ quote" for Issue 3).
- [ ] Hover tooltips (typst-ide `tooltip`): glass popover, 12 px, max 360 wide, appears after 500 ms, never on scroll.
- [ ] ⌘-click / F12 go to definition (labels, imports, functions) across files.
- [ ] Format-preserving commands: toggle bold/italic (⌘B/⌘I wraps `*…*`/`_…_`), insert heading level, wrap in `#figure`, comment toggle (⌘/).

### 2.2 Tabs, files and layout (03A, 03C)
- [ ] File tab strip (34 px): tabs in Geist/JetBrains Mono 12 px muted, active tab: pill `#0000000B`-ish (pull exact from Paper) with 600 text + accent dot when the file has changes since the last version (Issue 4 supplies "since last version"; until then: dot = unsaved-to-disk). "+" at the far right opens a menu: New chapter, New file…, Add figure… (copies an image into `figures/` and inserts a `#figure(image(…))` snippet).
- [ ] Tabs: reorder by drag (1:1, `spring.momentum` on drop), close on hover ×, middle-click close, ⌘W close, ⌘⇧[ / ⌘⇧] switch. The Preview and Notes can also be tabs (03C/03D: "Preview" tab with doc icon and × ; preview tab = full-width preview with zoom controls in the page pill "− 100% +").
- [ ] Split view: editor | 12 px split handle (grip 4×36 `#D1D5DE`) | right pane. Drag 1:1 with pointer capture; min widths 420 (editor) / 360 (pane); rubber-band at limits; double-click resets to 50/50. Persist ratio per project.
- [ ] Toolbar (Manuscript): title = current chapter's first heading (15/700), subtitle "chapters/03-retrieval.typ · edited just now" (relative time updates every minute). Right: segmented **icon** control [Preview | Notes | Paper | Focus] (labels visible on the selected segment like "Preview" in 03A / "Notes" in 03B). Notes & Paper segments are present but show "Available after research features" in dev until Issue 3. Primary "Export PDF" (upload icon) opens the 06A sheet.
- [ ] Status bar (30 px, 03A/03E): left "● Compiled in 38 ms" (green 6 px dot) or "● 1 error · line 24" (red, 600 weight, clickable → jumps to error) or "Compiling…" (accent spinner after 300 ms only), "No errors"/"2 warnings" (clickable → diagnostics popover list); right: word count of current chapter ("3,412 words"; click toggles chapter/total), "Ln 24, Col 46" (Geist Mono 10.5).

### 2.3 Outline in the sidebar (03A)
- [ ] OUTLINE section lists chapters from `thesis.toml [outline]` (number in 18 px slot, title, trailing: green ✓ if `done`, else progress `60%` = words / target_words, hidden if no target). The current chapter is highlighted (accent text + accent-soft row) and expands its level-2 headings (3.1, 3.2) as indented 12/22 rows from `typst-tools` heading extraction of that file (instant, no engine needed).
- [ ] Click chapter → open file at top. Click subsection → scroll editor to heading (centered) and preview to its page.
- [ ] Context menu: Rename chapter (renames heading + file + updates `main.typ` include via AST edit), Set target words…, Mark as done / not done, Move up/down, Delete (moves file to Trash, confirmation only for this destructive action). Drag to reorder (updates manifest + `#include` order in `main.typ`).
- [ ] "New chapter" creates `chapters/NN-slug.typ` with `= Title <ch:slug>` and adds the include.

---

## 3. Live preview (03A right pane, 03C tab)

- [ ] Pane: canvas `#F1F2F6` radius 12, header 42 ("Preview" 13/600 + status chip slot + pop-out ↗ icon button top-right that moves the preview into a tab; ⌥-click opens a separate window for a second monitor).
- [ ] Pages: virtualized vertical list of page frames (white, `--sh-page`, radius 2) sized from `PageMeta` (pt → px at zoom). Fit-width by default (548 px page in 630 pane in the design). Each page is an `<img src="twpreview://…/N.svg?h=HASH">`; new images are **decoded off-screen** (`img.decode()`) and swapped atomically → zero flicker. Placeholder while loading = white page with faint skeleton lines.
- [ ] Viewport reporting → engine `Viewport` (debounced 100 ms) so visible pages are pre-rendered.
- [ ] **Cursor sync** (03A): on cursor move (debounced 60 ms) call `JumpFromCursor`; draw a 3 px accent bar in the preview's left margin spanning the paragraph's line boxes (as in design), and auto-scroll the preview to keep it visible **only if** it is off-screen (smooth scroll with `spring.default`).
- [ ] **Click to source**: click anywhere on a page → `JumpFromClick` → open file, place cursor, flash the line bg (`#2F6BEB1F` fading over 600 ms). Links in preview open in the browser on ⌘-click.
- [ ] **Page pill** (glass, bottom center): ‹ › buttons, page dots (5 dots, current one an 18 px accent capsule; the dots represent relative position, e.g. 23/42 → 4th of 7), "23 / 42" (13/500), and in tab mode a divider + zoom "− 100% +". Keyboard: ⌥↑/⌥↓ prev/next page in preview, ⌘+/⌘− zoom when preview focused, ⌘0 fit width. Pinch-to-zoom (trackpad `gesturechange`/`wheel` with ctrlKey) anchored at the pointer, rubber-banded at 50%/400%.
- [ ] **Error state (03E)**: preview header shows a grey chip "◷ Showing last successful build · 2 min ago" (glass pill style), the last good pages remain, the cursor-sync bar turns grey.
- [ ] Scroll positions are preserved per file and across recompiles (anchor to the page+offset under the cursor sync bar).

---

## 4. Diagnostics & quick fixes (03E)

- [ ] Map engine diagnostics to CM6 lint: error line gets bg `#FF3B300F` + line number in red; the error range gets a red wavy underline (`#FF3B30`, 1 px, 3 px period); warnings in `#FF9F0A`.
- [ ] **Inline diagnostic card** (03E): appears under the line when the cursor enters an error range or on click of the underline; white card with 3 px red left border, radius 10, shadow like popover, width ≤ 400: title 13/600 (humanized), body ("Did you mean @corrigan2024segmentlevel?" with the suggestion in accent mono), actions row: link-buttons "Fix" and secondary actions ("Add to refs.bib…"), and the shortcut hint "⌘." right-aligned. ⌘. applies the first fix. Esc dismisses. Typing continues normally (card never steals focus).
- [ ] `diagnostics::humanize()` table in Rust maps common Typst messages to friendly copy (the design promises "friendly error messages"). Initial set (≥ 15): unknown citation key, unknown label/reference, file not found, unknown font, unclosed delimiter, expected expression, unknown variable/function, type mismatch in common functions, package not found/download failed, image format unsupported, duplicate label, bibliography missing, math syntax errors. Each keeps the original message available under "Details".
- [ ] Quick-fix providers (trait `QuickFixProvider` in Rust, results include text edits and/or UI commands):
  - Unknown cite key → nearest keys by Damerau-Levenshtein over refs.bib keys **and** (when Issue 3 lands) library keys; "Add to refs.bib…" invokes Issue 3's Add Paper sheet prefilled (until then: opens refs.bib at end with a stub entry).
  - Unknown label → nearest labels.
  - Unknown font → list installed fonts.
  - Missing file → "Create file" / pick existing.
- [ ] Status bar error counter + diagnostics popover list (click item → jump).

---

## 5. Spell check (`crates/spell`)
- [ ] `spellbook` with dictionaries installed as components (`dict:en_US`, `dict:de_DE`; installed on first enable). Languages from Settings › Editor › Spell check ("English (US) + German"). A word is correct if any active dictionary accepts it.
- [ ] Typst-aware tokenization with `typst-syntax`: only `Text`/markup text nodes; skip math, code, raw, labels, refs/cites, URLs, and words with digits.
- [ ] UI requests checks for the visible range (debounced 300 ms, incremental by changed lines). Decorations: dotted underline `#FF3B30` 1.5 px. Right-click (or ⌘;) → glass menu: up to 5 suggestions, "Add to project dictionary" (stored in `dictionary.txt` at project root, versioned), "Ignore". Budget: ≤ 5 ms for a visible page of text.

---

## 6. Title & Front Matter (04A)

### 6.1 Data flow
- Template fields come from `template.toml` `[[fields]]`, `[[front_matter]]`, `[typography]` (Issue 1 format).
- Values live in the project's `template.typ` `#let config = (…)` dictionary. `crates/templates::config` reads it with `typst-syntax` and performs **AST-precise edits** (replace only the value expression of one key; keep comments/formatting; add missing keys in schema order; never rewrite the whole file).
- Form change → edit `template.typ` buffer through the DocumentStore (same path as typing, so undo works and it appears in History) → compile → preview updates live ("Preview ● Live").

### 6.2 Left column ("Form" mode)
- [ ] Header "Title & Front Matter" + "Every change is written to `template.typ`" (mono), segmented **Form | Typst** (Typst shows a CM6 editor on `template.typ`, scrolled to `config`; edits there reflect back into the form live, parse errors show an inline note and freeze the form until fixed).
- [ ] **TITLE PAGE** rows (icon 16 + label 13 muted in a 110 px label column, value right): Title (multiline field, focus = outlined accent field as in design), Author, Degree (select), Supervisor, University, Submission (date picker popover), Logo (thumb + filename + "Replace" link; accepts SVG/PNG/PDF, copied to `figures/`).
  - Rows come from the template's `[[fields]]`, so the Münster template shows its own set: Title, Author, Email, Student ID, Degree, Supervisor (optional), First assessor, Second assessor, University (fixed, read-only), Location, Submission, Logo. The 04A design shows the TU Munich subset; keep its row styling for every field.
  - Front-matter rows with `movable = false` (Münster: Abstract, Table of contents) have no drag handle; the others can be reordered among themselves. The Declaration row shows an info hint: "Check the exact wording required by your examination office."
- [ ] **FRONT MATTER** ("Drag to reorder"): rows with ⋮⋮ handle, label, optional inline controls (Abstract "EN + DE" language menu; Table of contents "− Depth 2 +" stepper), trailing Toggle. Disabled rows render muted text. Drag reorder with 1:1 tracking, neighbors shift with `spring.default`, drop with `spring.momentum`. Writes `config.front-matter` order + flags.
- [ ] **TYPOGRAPHY & CITATIONS**: Body font select ("Libertinus Serif, 11 pt"; font + size), Citations select ("IEEE — numeric [1]", "APA — author-year", "Chicago — author-date"; Issue 3 extends with more CSL).
- [ ] Field focus ⇄ preview: focusing a field calls `JumpFromCursor` on the field's value span in `template.typ` and shows the accent outline box + a small accent label pill ("Title") on the preview where it renders (04A).

### 6.3 Right column (preview)
- [ ] Header "Preview ● Live" (green dot), "Template: Uni Münster ⇕" select with the "Unofficial" pill (switch template or variant: maps fields by key, lists lost fields in a confirmation popover; "Update template" appears when a newer adapter version is installed), "‹› Open template.typ" button (opens the file in Manuscript).
- [ ] Shows the front-matter pages (title page + contents, then abstract etc. when scrolling) side by side, 2-up, on the canvas. Hint at bottom: "↖ Click anything on the page to jump to its field" → `JumpFromClick`; if the span is inside `config`, focus that field (and flash it); otherwise open the source location.

---

## 7. Export (06A, 09A, 09B)

### 7.1 Export presets (stored in `thesis.toml`)
```toml
[[export.presets]]
id = "submission"; name = "University submission"; default = true
format = "pdf"; standard = "pdf/a-2b"; inputs = { tw-mode = "final", tw-link-color = "black" }
description = "Archival PDF/A with black links and the signed declaration."
[[export.presets]]
id = "review"; name = "Supervisor review"; format = "pdf"; inputs = { tw-mode = "review" }
diff_against = "last-milestone"     # Issue 4 implements; until then the preset exports without marks
description = "Line numbers, wide margins and changes since {base} marked."
[[export.presets]]
id = "source"; name = "Source bundle"; format = "zip"
description = "All .typ files, refs.bib and figures as a .zip."
```

### 7.2 Export sheet (06A), opened by toolbar "Export PDF" / ⌘⇧E
- [ ] Eyebrow "EXPORT THESIS", filename title 30 px ("When to Retrieve" + muted ".pdf"; click to rename), meta "47 pages · 2.4 MB · built from v24" (size is estimated from the last export or computed by a dry run; version from Issue 4, fallback "built from current draft").
- [ ] Rows: **Format** select (PDF for reading and sharing · PDF/A-2b for archiving · Source bundle .zip), **Embed all fonts** toggle (always on for PDF/A; Typst embeds fonts anyway, so off = subset only), **PDF bookmarks from outline** toggle, **Save as milestone** toggle with subtitle ("Final submission" · PDF attached to v25) → only visible when Issue 4 capability `vcs.milestones` is registered, **More options** disclosure (page range, front matter numbering "roman", link color "print"/"screen", include drafts/comments off).
- [ ] Footer: "Saves to ~/Thesis/Exports" (click to change), "Pinned compiler · Typst 0.14.1 · sha 8f2c·91ab" (mono, from installed component), Cancel, **Export**.
- [ ] Export runs in the background via the engine; the sheet closes immediately and a toast tracks progress ("Exporting… 12/42 pages") then success (09B).

### 7.3 Export page (09A/09B) (sidebar › Export)
- [ ] Page budget header: big number "42" (40/700) + "of 80 pages" (20 muted), right "38 pages to the limit" (or red "6 pages over the limit"), 3 px progress bar (accent; turns `#FF9F0A` above 90% and red above 100%), meta "12,480 words · 64 references · 6 chapters" (from `DocumentInfo` + cited keys + outline).
- [ ] **PRESET** list as radio rows (selected = accent-soft card with accent title + "Default" tag), right-aligned mono format tag ("PDF/A-2b", "PDF · diff v22", ".zip"). Footer row "Saves Thesis_v24.pdf · Typst 0.14.1" + primary "Export PDF" (label adapts: "Export ZIP").
- [ ] **LAST EXPORTS**: rows (filename 13/500, meta "Supervisor review · 38 pages · 2.1 MB", version mono, date, "Show in Finder" link). The fresh export row gets green tint `#F0F8F2` (pull exact) with "✓ Just now" for 10 s then settles.
- [ ] Toast (09B): "Exported Thesis_v24.pdf", "PDF/A-2b validated · 42 pages", actions Show in Finder / Open.
- [ ] Export index persisted in `exports/.index.json` (gitignored) so the list survives restarts. Filename pattern setting: `{short}_v{version}{-preset}.pdf`.
- [ ] Source bundle: zip of git-tracked project files (falls back to all files except `exports/`, `.thesis/`), streaming with `zip` crate.
- [ ] Hook for Issue 4: `ExportHooks::after_export(result)` (save version on export, milestone), and `ExportHooks::review_diff(base)` (inject diff markup). Define the trait now with no-op default.

---

## 8. Settings panes

- [ ] **Editor** (exactly 10A): APPEARANCE: Font (select: JetBrains Mono, SF Mono, Menlo + size stepper "14 pt"), Line numbers toggle, Wrap long lines toggle ("Soft-wraps at the pane edge — the .typ source is never changed."). PREVIEW & SPELLING: Live preview segmented (Every keystroke | After 400 ms pause), Spell check select (languages, multi). CITATIONS (rows owned by Issue 3 but rendered here: Citation autocomplete, Show cite key under paper titles). COMPILER: "Typst version · Pinned for this thesis so the PDF never shifts between machines." value "0.14.1 (pinned)" + "Change…" (popover listing installed & available versions with sizes; changing installs if needed, re-pins `thesis.toml`, recompiles, and warns that layout may shift).
- [ ] **Export**: default folder, filename pattern, default preset, "Open PDF after export".

---

## 9. Demo seed additions
- [ ] Seed the Master's thesis with real chapter content matching 03A (Table 3.1 granularity, footnote, citations to seeded keys), a Münster template config (variant master; the 04A layout with Münster values per overview §1.4), page limit 80 set in thesis.toml, and 3 prior export records (Thesis_v22_review.pdf, Thesis_v20_ch2.pdf, thesis-source-v18.zip).
- [ ] Seed one deliberate error scenario (`--demo --scenario=compile-error`) reproducing 03E (`@corrigan2024sirg`).

---

## 10. Acceptance criteria
- [ ] Typing in a 42-page thesis: preview updates with **p50 ≤ 60 ms / p95 ≤ 150 ms** keystroke-to-visible (measure with a dev overlay logging `performance.now()` from keydown to image swap). Editor input latency ≤ 8 ms. Report numbers.
- [ ] No preview flicker during continuous typing (record a screen capture at 120 fps, inspect frames).
- [ ] Cursor-sync bar and click-to-source work across files (chapter files included from `main.typ`).
- [ ] 03E: invalid cite key shows red wavy underline, inline card with "Did you mean", Fix (⌘.) corrects it, status bar shows "1 error · line 24", preview shows "Showing last successful build".
- [ ] 04A: editing Title updates the title page live, toggling List of tables removes it, reordering front matter reorders pages, Form ⇄ Typst stay in sync, clicking the title on the page focuses the Title field.
- [ ] Export: PDF, PDF/A-2b (validates; Typst reports compliance) and Source bundle work; toast and Last exports update; files open in Preview.app.
- [ ] Spell check flags "teh" in prose but not inside `$math$`, `#code`, `@cites`, `<labels>`.
- [ ] External edit of a chapter in another editor reloads cleanly (clean buffer) or shows the conflict bar (dirty buffer).
- [ ] Kill the engine process manually (`kill -9`) → app shows "Restarting compiler…" and recovers within 1 s with the last pages still visible.
- [ ] Screens 03A, 03C, 03E, 04A, 06A, 09A, 09B, 10A Editor match Paper (screenshots in `.context/screens/issue-2/`).
- [ ] Tests: engine protocol round-trips; incremental edit vs full compile produce identical page hashes; AST config edit preserves comments/formatting (insta snapshots); humanize table; quick fixes; export presets; spell tokenizer skips.

## 11. Risks & notes
- UTF-16 (CodeMirror) vs byte offsets (Typst): convert in **one** place (`DocumentStore`), with property tests.
- Typst API changes between versions: keep all `typst::*` usage inside `crates/typst-engine/src/compat/` so future versions only touch that folder.
- Large SVG pages (big figures, plots): enforce the PNG fallback threshold and cap concurrent decodes in the UI (max 3).
- Don't block compile on font discovery: build the font book once per engine start and cache its index on disk.
