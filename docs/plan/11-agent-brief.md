# Issue 11: agent brief

Issue file: `docs/plan/11-citation-helper.md` (all § numbers below point there). Status: `docs/plan/11-status.md`.
Lead branch: `rabat/orchestrate-issue-11` (workspace `rabat`).

## Goal
One citation style per document, chosen by example. A sentence copied in a paper is pasted as a quote with its citation and
printed page, correct for Typst and LaTeX. A new project is set up in six calm steps beside a page that changes with each choice.

## Owner decisions (gate 1, 2026-12-26)
- All five steps of the issue are in this run. **Step 1 becomes its own pull request first**, because Issues 12 to 14 build on it.
- C1 to C9 and N1 to N4 as recommended in the issue file. C3: changing the style rewrites the recognised page texts, one Undo.
- Field hints as listed in the issue file. The hint is shown, never applied.
- GitHub: the orchestrator may push and open the pull request for step 1; the owner merges it. Everything later: ask first.
  Workers push only their own `11/<slice>` branch. No tags, releases, issues, labels or settings.

## Owner decisions (gate 2, 2026-12-27)
These win over older text in the issue file and in the design section below.
- **Style picker**: half list, half page. A row is only the style's name and one grey example. The page is full height: short text at the
  top that shows a citation, a long quote and so on by describing itself, much empty space, the references at the bottom.
- Typst and LaTeX look **the same**. Only "Add your university's style file" is Typst only. When the template sets the style, the same view is
  shown with every option greyed out.
- **08A has no style button.** One document has one style; it is changed in Document Settings (and as a default in Settings).
- **Printed pages are found automatically.** Nobody types a page number: PDF label, then the number printed on the page, then the entry's
  range, then the PDF page. No board 18E, no "Set printed page", no manual field.
- **New Project has seven steps**: the template gets its own page that works for many templates (18I); fonts, size and parts are the next
  page (18M). Fonts: the typical ones, any installed font, a font file. Size: any value. "How do you cite?" is the picker itself.
- "Where is it kept?": without "Your supervisor sees it only if you invite them"; each explanation on one line.
- A font that isn't bundled is copied into the project (`fonts/`), so that export, other computers and co-authors get the same document.
- **Boards approved (2026-12-27).** LaTeX does not offer Harvard. One click on a style changes it at once, with Undo.
- No pull request for step 1 by the orchestrator: the owner said no. Don't use the owner's saved GitHub login.

## Shared rules
- **Ownership across issues: overview §13.2 binds you.** Settings panes, `keyboardMap.ts`, `actions.ts`, `menu.rs` belong to Issue 13
  (we change one settings row); paper import belongs to Issue 14; completion with Tab stops and the document bar to Issue 12.
- **`tw_core::citation` is the only list of styles** (`crates/core/src/citation.rs`). Ids: `apa`, `ieee`, `chicago-author-date`,
  `harvard-cite-them-right`, `chicago-notes`, `mla`, and for biblatex `authoryear`, `numeric`, `alphabetic`. Per style: name, Typst
  name, biblatex style + TeX package, kind (`author-date`, `author-page`, `numeric`, `label`, `notes`), page wording (`labelled` =
  "p. 4", `bare` = "4"). The UI gets it from `citations_styles()`. An unknown id is shown as it is, with labelled pages.
- **`citations_context(project_id, path) -> CiteContext`** answers everything an insertion needs: syntax (decided by the target
  file), bibliography package, csquotes loaded, style id, page wording (already resolved: biblatex is always bare, because it adds
  "p." or "S." itself), main language. It reads the live document text, so nothing is cached in the UI.
- **One insert function**, pure, in `ui/src/features/research/format.ts`: `citationText({ context, keys, pages, quote, form })`,
  `pages = { from: string, to?: string } | null` (printed pages as text), `form = "normal" | "prose"`. Every insertion goes through it.
- Plain BibTeX does take a page: `\cite[p.~4]{key}` is standard LaTeX. The comment in `format.ts` that says otherwise is wrong.
- **Printed pages** come from `library_printed_pages(project_id, citekey)` (owner: `pages`): one label per PDF page and the source
  (`label`, `entry`, `manual`, `pdf`). Until it is merged, callers pass the PDF page number.
- **Changing the style** goes through one command, `citations_set_style(project_id, style)` (owner: `styles`); Document Settings and
  the picker both use it. Undo never overwrites text typed after the change; a place that can't be restored stays and is reported.
- **Examples** are generated, never typed by hand: `cargo xtask citation-examples` writes
  `ui/src/features/citations/styles/examples.json`: per engine and style `single`, `multi`, `quote` and `list`, each a list of parts
  `{ text, part?: "who" | "year" | "page" | "title", italic?, sup? }`.
- **New Project**: `CreateProjectParams` gets optional `citation_style`, `body_font`, `body_size`, `parts`, `page_limit`,
  `abstract_languages`. Nothing set = byte-identical files to 0.9.0 (test).
- Demo data lives in `fixtures/demo`. All UI words through `t()`; shortcuts from `~/shell/keyboardMap.ts`; `{ mac, windows, linux }`
  forms where they differ. New deep links also go into `scripts/screens/artboards.tsv`.
- No store migration is expected. If you need one, stop and say so in the report.
- `bindings.ts`: never merge by hand, run `cargo bindings`. `Cargo.lock`, bindings and `i18n/en` are shared: small commits, merge the
  lead branch often.
- Real-engine tests use `TW_ENGINE_BIN` and `TW_TEX_ROOT`; both are set for you. A skipped test proves nothing: say so.
- Mac, Windows and Linux behave the same. Clipboard code uses plain text only.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, in this order, new row at **y 20880**, starting at x 0. Codes `18A` to `18L` are reserved for this issue; check that the
area is free, other issues draw at the same time. Duplicate the closest board, keep the 1520×930 window. States and exact values go in
side frames on the board.

**Group 1: citation styles** (§2, §3, §7)
1. **18A Citation style — Picker**: Typst document, APA is the style, IEEE is pointed at. Three groups (Names in the text, Numbers,
   Footnotes), each row with its example (table in §7, use those exact texts), sample page beside it, coloured parts who / year / page with
   legend (never colour alone), line about what will change, line on asking the supervisor, soft hint "Often used in Computer Science".
   Last row: add your university's style file (`.csl`). Side frames: nothing chosen; bad `.csl` file; own style in the list.
2. **18B Citation style — LaTeX**: only the styles LaTeX can do, plus "Author and year", "Numbers", "Letters and year". Side frames:
   package installing; offline (style stays, clear reason).
3. **18C Citation style — Set by the template** (ACL, IEEE): read-only, with its example.
4. **08A Citations**, change in place: the inspector's IEEE | APA switch becomes a button with the document's style that opens 18A. Side
   frame: the toast "Style is now Chicago · 14 page numbers adjusted · Undo", and the list of places that were not recognised.
5. **04A Document Settings** and the default-style row of Settings: side frames only, on 18A, showing the row that opens the picker.

**Group 2: quote with the citation** (§4, §5, §6)
6. **18D Write — Quote pasted**: from 03A/03I. The quote with its citation in the text, toast "Quoted from Khan 2018, p. 4 · Paste as plain
   text". Side frames: "PDF page 4 · Set printed page"; paper from another project ("Add to this project's library"); pasted in a note.
7. **18E Read — Printed page**: from 02A. Where one says "This page is printed as page …". Quiet, small.
8. **03I Write — Cite from your Library**, change in place: four key hints on one line (cite, with page, quote, in the sentence), with a
   side frame for Windows key names and one for plain BibTeX (three hints).

**Group 3: New Project** (§8), from the onboarding boards 11B/11C and 00C/00D. Question on the left, page on the right with the short
list of answers below it, dots, Back, Close, "Create now" from step 2 on with ⌘↩.
9. **18F** What are you writing? · **18G** What is it about? · **18H** How do you want to write? · **18I** How should it look? ·
   **18J** How do you cite? (picker from 18A, nothing chosen by the user yet, template default marked) · **18K** Where is it kept?
10. **18L New Project — States**: LaTeX still downloading; offline; narrow window (1100 px); started from the gallery (step 2); an entry marked
    "changed"; template sets the style, so step 5 is left out; page shown as ready-made picture.

Not in these boards: Issue 12's Blank document (it adds its own card to 18F later), Issue 13's settings page.

## Slices
Worktrees `.context/tmp/11-<slice>`, branches `11/<slice>`.

### insert (wave 0, no new screens; becomes the first pull request)
- **Outcome:** §1 complete. First commit = the contracts: `tw_core::citation`, `citations_styles`, `citations_context`, `citationText`.
  Then every caller uses them: Q, Cite in the Library, "Insert quote" in notes, ⌘↩ in both pickers, drag and copy from Highlights, Citations
  "copy keys". Block quote from 40 words. `bibliographyFor`, its cache and `latexCiteCommand` are gone.
- **Default style (G2):** settings get an optional style; none = "Template default" (first in the menu). A stored old `ieee` counts as
  none, any other stored value is kept. `scaffold.rs` writes the style only if the template and engine can do it.
- **Owns:** `ui/src/features/research/**`, `write/intel/library.tsx`, `write/intel/completion/{libraryProvider,latexCites}.ts`,
  `write/latex/bibliography.ts`, `reader/HighlightsView.tsx`, `notes/actions.ts`, `crates/core/src/citation.rs`, `commands/citations.rs`, the
  one settings row and `CitationSettings`, `docs/user/{citations,notes-and-highlights}.md`.
- **Tests:** a table test over Typst, biblatex, natbib, plain BibTeX × with/without page × quote/cite × en/de; `citations_context` follows a
  preamble edit; a default project is byte-identical to 0.9.0; the setting changes a new Typst project; a compile test of an inserted quote
  in the LaTeX Thesis and in a natbib document.

### styles (wave 1)
- **Outcome:** §2 for Typst, §3, own `.csl` and MLA. All Typst styles selectable in every template, also in projects with an older pinned
  template. `citations_set_style` with page rewrite and Undo (`scan_citations` returns the page-text range). The Citations entry and
  `citation_detail` show the real style; `CiteStyle` is gone. Corrected MLA file with authors and license. `cargo xtask citation-examples`
  for Typst.
- **Owns:** `crates/core/src/citation.rs` (after insert), `crates/typst-tools`, `crates/doc-tools`, `typst-engine/src/compat/refs.rs`,
  `services/{library_citations,frontmatter}.rs`, `crates/library/src/view.rs`, `crates/xtask` (examples), `templates/{plain-report,uni-ms-thesis}`.
- **Tests:** §3 table on the real engine; reference lists per style (article, book, chapter, website, thesis; 1, 2, 3, 21 authors), differences
  from the published examples listed in the report; APA → Chicago → APA over 3 chapters and 20 pages is byte-identical; Undo after further
  typing; a bad `.csl` changes nothing; examples are up to date.

### pages (wave 1; the "printed page" field waits for gate 2)
- **Outcome:** §5. `library_printed_pages`, `first_page` on the attachment, setter command, selection over two pages.
- **Owns:** `crates/pdf`, `crates/library/src/model.rs` (one field), a new `services/printed_pages.rs`, `reader/PdfView.tsx` selection,
  demo papers (one with page labels, one with a `pages` range).
- **Tests:** order label → entry → PDF page; a range that doesn't match the page count is ignored; roman labels; old paper files unchanged.

### create (wave 1)
- **First:** measure how long the first page of `plain-report` and `uni-ms-thesis` takes from a changed choice to the picture (release engine,
  5 runs, median). Write the numbers into the report and commit message. Over 300 ms → ready-made pictures for the layout, live only for the style.
- **Outcome:** §8 back end: new optional params, "English & German" fixed (G12), last or onboarding engine as default (G11), preview command
  `new_project_preview(params)` with sample text, newest request wins, scratch folder always removed.
- **Owns:** `crates/templates/src/scaffold.rs`, `crates/core/src/project/summary.rs`, `services/new_project_preview.rs`, template previews.
- **Tests:** every kind × engine × template compiles with style, font and parts; nothing set = same files as 0.9.0; no scratch folder left.

### latex (wave 2, after styles)
- **Outcome:** §2 LaTeX: APA, IEEE, MLA, Chicago through biblatex, package installed when the style is chosen, offline message, `Style '…' not
  found` recognised, ACL and IEEE read-only, LaTeX examples. If `biblatex-chicago` doesn't fit the thesis setup, leave it out and say so.
- **Owns:** `crates/latex-host`, `crates/latex-tools`, `templates/{latex-thesis,acl-paper,ieee-conference}`, LaTeX part of `citations_set_style`.
- **Tests:** each style compiles in LaTeX Thesis (real TeX) with a page citation in en and de; failed install leaves the document unchanged.

### fonts (wave 2, no new screens)
- **Outcome:** `fonts_list`, chosen fonts travel with the project, one source for a project's font folders, sizes in half points; Typst and LaTeX.
- **Owns:** `services/fonts.rs` (new), font folders in `services/{export,diff,write,thumbnails,template_preview,new_project_preview}`, font part of
  `frontmatter.rs` and `scaffold.rs`. The style part of these files belongs to `latex`.
- **Tests:** a font that exists only in the project is embedded by preview, export and comparison, in Typst and LuaLaTeX.

### paste (wave 2, after pages and gate 2)
- **Outcome:** §4 and §6: ⌘C in the reader, ⌘V in text and notes (also the Notes window), ⇧⌘V plain, ⇧↩ in the `@` picker.
- **Owns:** reader copy handler, new `ui/src/features/research/copiedQuote.ts`, editor paste extension, notes paste, picker hints.
- **Boards:** 18D, 03I.
- **Tests:** paste only when the clipboard text matches; one undo step; plain in code, math, comments, cite commands, preamble; other project;
  quotes inside quotes; plain text for other apps.

### picker (wave 2, after styles and gate 2)
- **Outcome:** §7 as one component, used in the Citations inspector, Document Settings and the settings row; later by `flow`.
- **Owns:** `ui/src/features/citations/**`, `frontmatter/TypographySection.tsx`, the settings row.
- **Boards:** 18A, 18B, 18C, 08A.
- **Tests:** keyboard and screen reader names; only the engine's styles; change line; Undo; hint table; works without engine or network.

### flow (wave 3, after create, picker and gate 2)
- **Outcome:** §8 screens as route `new-project`. The stage moves out of onboarding once and both use it. The old sheet, 00C and 00C-tex go.
- **Owns:** `ui/src/features/projects/newProject/**`, `NewProjectSheet.tsx` (removed), `features/onboarding/{StepLayout,Onboarding}.tsx`,
  callers of `openNewProject`.
- **Boards:** 18F to 18M.
- **Tests:** ⌘↩ from every step; all six steps by keyboard; changed answers keep fitting later ones; prefill from gallery and onboarding;
  answers survive closing; offline.

## Waves
0: insert (+ design). 1: styles, pages, create. 2: latex, fonts, pages (automatic numbers), then paste and picker after the design. 3: flow. Then review, `CHANGELOG.md`, `ROADMAP.md`, overview.
Acceptance: the list in the issue file. The try-out with three students is the owner's, before the release.
