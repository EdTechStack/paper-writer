# Issue 11: Citation helper and a guided New Project

> Read `00-overview.md` first. Requires Issues 3 and 6 (merged). Added 2026-12-26 (owner).
> Runs in parallel with Issues 12 to 14 (rules: overview §13.2).
> Sources: [Discussion #21](https://github.com/EdTechStack/paper-writer/discussions/21) ("a citation/reference
> helper is what students ask for first", "APA first, then MLA and Chicago", "pick the style once per document")
> and the `ROADMAP.md` item **Quote with the citation**.
> Owner, 2026-12-26: choosing a style must **show** what each style does, and creating a project should feel like
> onboarding, where every option shows what it means (§7, §8).
> Design first: the visible changes in §9 go to Paper and get the owner's approval before code.

## Goal (plain words)
- A student picks **one citation style for the document**, once. Every citation and the bibliography follow it,
  also when they change their mind later.
- They mark a sentence in a paper, press **⌘C**, go to their text and press **⌘V**. The sentence arrives as a proper
  quote, **with the citation and the printed page number already attached**.
- What the app inserts is right for that style, for the document's language, and for Typst **and** LaTeX.
- Nobody has to know what "Chicago author-date" means. They **see the same sentence in every style** and pick the one that
  looks like what their university asks for.
- A new project is set up in a few calm steps, one question each. A page beside the question **changes with every choice**.

## What exists today
Most of a citation helper has shipped. This issue finishes it; it does not build a second one.

| Works today | Where |
|---|---|
| `@` picker with library papers; ⌥↩ with page; ⌘↩ quote a highlight | `write/intel/completion/libraryProvider.ts`, `write/intel/library.tsx` |
| Reader: select text → pill → "Quote in Ch 3" (Q) puts a quote with citation at the last cursor | `reader/PdfView.tsx`, `research/actions.ts` |
| Citations view: health checks, "Did you mean", BibTeX, formatted entry | `features/citations/`, `services/library_citations.rs` |
| One style per document: Document Settings › Typography & citations (Typst: IEEE, APA, Chicago author-date) | `services/frontmatter.rs`, `template.toml [typography] citation_styles` |

### Gaps found (checked 2026-12-26 in the code and with the Typst 0.15.1 engine)
| # | Gap | Evidence |
|---|---|---|
| G1 | **Quote and Cite insert Typst code into LaTeX projects.** Q, the Library's Cite and the notes' "Insert quote" write `"…" @key[p. 4]` into a `.tex` file. The user docs say LaTeX works. | `quote()`/`cite()` in `research/actions.ts` always call `quoteText`/`citeText`. `latexQuoteText`/`latexCiteText` exist and are tested, but nothing calls them. |
| G2 | **Settings › "Default citation style" does nothing.** | `CitationSettings::default_style` is saved but never read. `scaffold.rs` always writes the template's first style (`"ieee"` for Typst). |
| G3 | **The page is the PDF page, not the printed one.** Page 4 of an article printed on pp. 4452–4467 is cited as "p. 4"; it must be "p. 4455". | `page + 1` in `research/format.ts`. Nothing reads page labels. |
| G4 | **The page text ignores the style.** Typst prints it exactly as typed. APA and IEEE want "p. 4"; Chicago (2020, 4) and MLA (Khan 4) want only the number. German documents also get "p." instead of "S.". | Engine test, table in §3. |
| G5 | ⌘C in the reader copies bare text: no citation, line breaks and hyphens from the PDF. Only a selected card in the Highlights list copies with a citation. | No copy handler in `reader/PdfView.tsx`. |
| G6 | A selection over two pages is cited with the first page only. | `readSelection()` in `reader/PdfView.tsx`. |
| G7 | The Citations inspector offers IEEE and APA as a preview switch. It does not show or change the document's real style. | `CiteStyle` has two values (`crates/library/src/view.rs`). |
| G8 | LaTeX Thesis offers author-year, numeric and alphabetic, but no real APA. A missing biblatex style is not installed by itself. | biblatex says `Style 'apa' not found`; `missing_file_in()` only knows `` File `x.sty' not found ``. |
| G9 | **The style menus are only names.** "IEEE", "APA 7th", "Chicago (author-date)": nothing shows the difference. | `settings/panes/Citations.tsx`, `frontmatter/TypographySection.tsx` |
| G10 | **New Project doesn't ask for the citation style**, and the template is a text menu. Pictures of the templates exist, but only in the gallery. | `projects/NewProjectSheet.tsx` |
| G11 | **New Project always starts on Typst**, also for people who chose LaTeX in onboarding. Only the very first project follows that choice. | `seed?.engine ?? "typst"`; nothing outside onboarding reads `onboarding.engine` |
| G12 | **"English & German" creates the same files as "English".** | `lang_code()` in `scaffold.rs` maps both to `en` |

G1 and G2 are bugs in the released 0.9.0. The owner has small fixes done separately (2026-12-26): check `main` first. Step 1 is small and can ship on its own.

## Owner decisions (recommendation first)
**Decided 2026-12-26:** C4 (⌘V pastes the quote with its citation) and N1 (New Project fills the window), both as recommended.
All others were confirmed as recommended at gate 1 (2026-12-26). Field hints (C9): APA for psychology, education, social sciences and business;
IEEE for computer science and engineering; MLA for languages and literature; Chicago notes for history, art history and theology; no hint
for any other field.

| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| C1 | Which styles, in which order? | **APA 7, IEEE, Chicago author-date, Harvard, Chicago notes** first, then **MLA 9** (needs C2). **Vancouver only when medical students ask.** | Matches the discussion. The first five come from the engine we ship. Typst's own `vancouver` **prints references without authors** in 0.15.1; if we add it, use `elsevier-vancouver`, which is correct. |
| C2 | MLA has a flaw in Typst: it prints "(Khan, 4)", MLA wants "(Khan 4)". | **Ship MLA with our own corrected style file** in the project folder. Tested: the result is "(Khan 4)". The same mechanism lets a user add **their university's `.csl` file**. | Alternatives: leave MLA out, or wait for a fix in Typst. Never label a style "MLA" that gets the citation wrong. |
| C3 | Changing the style later | The app also **rewrites the page texts it recognises** (`p. 4` ⇄ `4`) in all chapters, as one step with Undo. Text it does not recognise stays and is listed. | Otherwise "consistent everywhere" is only half true. Alternative: a hidden rule in our templates; then the file says something else than the page shows, and it fails in imported projects. |
| C4 | What does ⌘V do after copying from a paper? | **Quote with citation.** The toast offers **Paste as plain text**; ⇧⌘V always pastes plain. | It is what the roadmap promises. Alternative: a separate "Copy with citation" command, which most people would never find. |
| C5 | Does pasting also save a highlight in the paper? | **Yes, as Q does today.** ⌘C alone changes nothing. | The quote can be traced back ("Used in Ch 3"). Needed to check quotes before submitting. |
| C6 | When does a quote become a block quote? | **40 words or more, in every style** (today: more than 140 characters). | [APA's rule](https://apastyle.apa.org/style-grammar-guidelines/citations/quotations). MLA counts lines (more than four) and Chicago gives about 100 words, so neither can be computed exactly from the text. One rule is easier to understand. |
| C7 | Citing inside a sentence: "Khan (2018) shows…" | Add **⇧↩** to the `@` picker. | Author-year writers need it all the time. Typst and LaTeX both support it. |
| C8 | How do we explain the styles? | **By example, in three groups: names, numbers, footnotes** (§7). One real sentence and one real list per style, the same everywhere in the app. | Describing styles in words needs terms that students don't know yet. |
| C9 | Do we suggest a style? | **Yes, softly:** "Often used in Computer Science", from the field of study. Never chosen silently; next to it: "Your university's rules come first." | Alternative: no hint. Then people who don't know keep whatever comes first. |
| N1 | What does New Project look like? | **The whole window, like onboarding:** question on the left, live page on the right, dots, Back. It replaces the 680 px sheet. | A bigger sheet is less change, but too narrow for question and page side by side. |
| N2 | How do experienced users stay fast? | Every step is already answered. **⌘↩ creates the project from any step** once there is a title. | Without this, a sixth project would be annoying. |
| N3 | What does it ask? | **Six steps** (§8). Things that depend on the template (student ID, supervisors) stay in Document Settings. | More steps feel like a form. Anything left out can be changed later. |
| N4 | Is the page on the right real? | **Real for Typst** when the engine and template are installed. Otherwise, and for LaTeX, the ready-made template picture. | LaTeX takes seconds per change and may still be downloading. |

---

**Changed at gate 2 (2026-12-27), these win over the text below:** the picker shows name and one grey example beside a full-height page; no
style button in Citations; printed pages are found automatically and never typed; New Project has seven steps (template alone, then fonts,
size and parts); own fonts and sizes. Details: `11-agent-brief.md`.

## 1. Step 1: Repair what is there (can ship alone)
- [ ] **One function decides what gets inserted.** `cite`, `quote`, the ⌘↩ picker, drag from Highlights and paste all
      go through it. Input: engine, bibliography package, style, document language, keys, printed pages, text. Pure and
      unit-tested, in `~/features/research/format.ts`; remove the duplicate `latexCiteCommand`.
- [ ] LaTeX (G1): `\autocite` / `\citep` / `\cite` by package (`bibliographyFor`), `\enquote{…}` only when csquotes is
      loaded, block quotes as `quote` environment. The target **file** decides the syntax, not the project.
- [ ] LaTeX pages: biblatex gets the **bare number** (`\autocite[4455]{key}`); it adds "p." or "S." itself, per style
      and language. natbib prints what it gets, so there the page text comes from the style table (§2).
- [ ] ⌘↩ (quote a highlight) also works in the LaTeX picker.
- [ ] Default style (G2): project creation uses the setting. New first choice **Template default**. A stored `ieee`
      is read as "Template default" once: the setting never had an effect, and otherwise new LaTeX theses would
      silently switch from author-year to numeric.
- [ ] `bibliographyFor` caches forever and `clearBibliography` is never called: clear it when the main file's preamble
      or the template changes.
- [ ] Correct `docs/user/citations.md` and `docs/user/notes-and-highlights.md`.

## 2. Step 2: One style per document
- [ ] **One style table in Rust** (`tw_core`), sent to the UI. It replaces the four lists of today (settings pane,
      `citation_style_label`, `template.toml`, `CiteStyle`). Per style: id, label with example, Typst name, biblatex
      style + TeX package (or none), kind (author-date, author-page, numeric, notes), page wording.
- [ ] `template.toml citation_styles` keeps its meaning "first = default", but no longer limits the choice. So
      projects with an older pinned template get the new styles too, without a template release.
- [ ] **Change the style where people look for it:** the Citations inspector's IEEE | APA switch becomes a button with the
      document's style that opens the picker from §7. Choosing one changes the document (same command as Document Settings). The entry below always
      shows the real style (G7), through the engine's `FormatReferences`, which already accepts every style.
- [ ] Changing the style rewrites the recognised page texts (C3): `scan_citations` also returns the range of the page
      text; edits run through `DocumentStore`. Recognised: `p. N`, `pp. N–M`, `S. N`, `N`, `N–M`. Toast: "Style is now
      Chicago · 14 page numbers adjusted · Undo". Undo restores the style **and** the text.
- [ ] **LaTeX** (G8): APA, IEEE, MLA and Chicago through `biblatex-apa`, `-ieee`, `-mla`, `-chicago` (all in TeX Live
      2026). The package is installed when the style is chosen, with the existing progress line; offline → the style
      stays unchanged and a clear message says why. Also recognise `Package biblatex Error: Style '…' not found` for
      imported projects. Harvard is not offered in LaTeX: no exact match exists.
- [ ] ACL and IEEE templates: the publisher sets the style. Show it read-only ("Set by the template") instead of a menu
      whose choices all fail.
- [ ] **MLA and own `.csl` files** (C2): the file is copied into the project as `styles/<name>.csl` and `template.typ`
      reads it (new `ConfigValue`), so the project still compiles without our app. Check the file before use (valid
      CSL, independent style); a bad file changes nothing. Our corrected MLA file keeps its authors and license
      (CC BY-SA 3.0). Typst projects only.

## 3. What each style must print
Typst prints the page text as typed, so the app must type it correctly. Measured with the shipped engine:

| Style | App inserts | Result | Today |
|---|---|---|---|
| APA 7 | `@khan2018[p. 4]` | (Khan, 2018, p. 4) | right |
| IEEE | `@khan2018[p. 4]` | [2, p. 4] | right |
| Harvard | `@khan2018[p. 4]` | (Khan, 2018, p. 4) | right |
| Chicago author-date | `@khan2018[4]` | (Khan 2018, 4) | wrong: "p. 4" |
| Chicago notes | `@khan2018[4]` | footnote ending in "4." | wrong: "p. 4" |
| MLA 9 | `@khan2018[4]` + our style file | (Khan 4) | not offered |

- [ ] "p." / "pp." in English, "S." in German; the document's main language decides. Ranges use an en dash.
- [ ] Vancouver-type styles print no page at all. If one is ever added, say so when a page is inserted.

## 4. Step 3: Quote with the citation
**Flow.** Mark a sentence in the paper → ⌘C → click into the text → ⌘V.
- [ ] ⌘C in the reader puts **clean text** on the clipboard (`normalizeQuote`: no line breaks, joined hyphens). In
      Word or a browser it pastes as normal text.
- [ ] The app also **remembers the source of the last copy** in memory (project, cite key, pages, position, text). On
      paste, if the clipboard text is exactly that text, it is a quote from that paper. No special clipboard format, so
      it behaves the same in WKWebView, WebView2 and WebKitGTK. After a restart it is plain text again.
- [ ] Paste in the manuscript inserts quote + citation through the §1 function: one undo step, cursor behind it, then
      the highlight is saved (C5) and the toast says "Quoted from Khan 2018, p. 4 · Paste as plain text".
- [ ] Paste in a **note** (main window or Notes window) inserts the note's own quote format with paper and page. The
      Notes window needs the copied source too: send it with the existing window events.
- [ ] Other places (code, math, comments, a cite command, preamble, title fields, search) → plain text.
- [ ] Paper from **another project**: offer "Add to this project's library" first (`library_add_to_project`). Never
      insert a key that does not resolve.
- [ ] Marks inside the quote: double quotes inside an inline quote become single ones; block quotes keep them.
- [ ] A copied area highlight (figure) pastes only the citation with its page.

## 5. The printed page number
- [ ] Find it in this order: **1.** page labels in the PDF (`page.label()` in pdfium-render 0.9.5), if they are more than
      1, 2, 3…; **2.** the entry's `pages` field, but only if its range has exactly as many pages as the PDF
      (4452–4467 = 16 pages); **3.** otherwise the PDF page.
- [ ] The user can correct it once per PDF: "This page is printed as page …". Stored with the attachment
      (`first_page`, optional; preprint and published PDF differ). Highlights keep the real PDF page as today.
- [ ] When only the PDF page is known, the toast says "PDF page 4 · Set printed page". A preprint has no other number,
      so this is a hint, not an error.
- [ ] A selection over two pages gives "pp. 4455–4456" (G6). The saved highlight still covers the first page only.
- [ ] No printed page for web pages and similar: insert the citation without a page.

## 6. Citing inside a sentence (C7)
- [ ] ⇧↩ inserts `#cite(<key>, form: "prose")`; biblatex `\textcite{key}`, natbib `\citet{key}`. Plain BibTeX has no such
      command: hide the hint there. `scan_citations` already knows these forms.

## 7. Step 4: See what a style does
One **style picker**, used in New Project, the Citations inspector, Document Settings and Settings › New projects.

**What it shows.** The same two sources in every style. One has one author, the other three: with one author, APA and
Harvard look identical. Real output of our engine (2026-12-26; only MLA with three authors is expected, not yet rendered with
our corrected file):

| Style | In the text | In the list at the end | In plain words |
|---|---|---|---|
| **Names in the text** | | | |
| APA 7 | (Khan, 2018, p. 4) · (Abernathy et al., 2020, p. 450) | Khan, R. (2018). *On Office Letters*. UPL. | Name, year and page. |
| Harvard | (Khan, 2018, p. 4) · (Abernathy, Ferraro and Lind, 2020, p. 450) | Khan, R. (2018) *On Office Letters*. Dhaka: UPL. | Close to APA. Up to three names are written out. |
| Chicago author-date | (Khan 2018, 4) · (Abernathy et al. 2020, 450) | Khan, Rahim. 2018. *On Office Letters*. UPL. | No "p.", full first names in the list. |
| MLA 9 (our file, C2) | (Khan 4) · (Abernathy et al. 450) | Khan, Rahim. *On Office Letters*. UPL, 2018. | Name and page. The year is only in the list. |
| **Numbers** | | | |
| IEEE | [1, p. 4] · [2, p. 450] | [1] R. Khan, *On Office Letters*. Dhaka: UPL, 2018. | Short numbers. The list follows the order in the text. |
| **Footnotes** | | | |
| Chicago notes | pattern¹ → ¹ Rahim Khan, *On Office Letters* (UPL, 2018), 4. | Khan, Rahim. *On Office Letters*. UPL, 2018. | The source is at the bottom of the page. |

- [ ] **Every row already shows its example**, so people compare without opening anything. The selected or pointed-at style
      also fills a sample page: a sentence, a longer quote and the list.
- [ ] **The parts have colours**: who, year, page. The same part has the same colour in every style and in the list, so one
      sees at a glance that MLA has no year and IEEE no name. A small legend names the colours; colour is never the only sign.
- [ ] **When changing an existing document**, one line says what will happen: "Names become numbers. The list is sorted by
      first use. 14 page numbers are adjusted." Choosing applies it, with Undo (§2).
- [ ] Under the list: "Not sure? Look in your university's guidelines or ask your supervisor." plus the hint from C9. The
      mapping field → style is a small table in Rust that the owner approves; unknown field → no hint.
- [ ] LaTeX shows only the styles LaTeX can do, with examples made by biblatex. Today's three choices get readable names:
      "Author and year", "Numbers", "Letters and year". Template-fixed styles show their example and "Set by the template".
- [ ] **The examples ship with the app** (JSON with marked parts), made by `cargo xtask citation-examples` from the real
      engines. So the picker is instant and works offline before anything is installed. A test makes them again and fails
      when they differ.
- [ ] Rows are a radio group: arrow keys move, screen readers read name, plain words and the example.

## 8. Step 5: New Project, step by step
**Frame.** The onboarding stage (`StepLayout`, step registry, dots, Back, `slideStep`), as route `new-project`. Left: one
question. Right: a page that shows the choices so far, with a short list below it ("Master's thesis · English · Typst · Uni
Münster · APA"); clicking an entry jumps to its step. The page uses sample text and says so.

| # | Question | Options | What people see |
|---|---|---|---|
| 1 | What are you writing? | Master's, bachelor's, PhD, paper, seminar report, exposé (and Blank from Issue 12) | One card each: small picture of the pages, usual length, what is inside ("Title page, abstract, chapters, declaration") |
| 2 | What is it about? | Working title, language, due date, page limit (optional) | The title appears on the page as you type. German changes the headings to "Inhaltsverzeichnis", "Einleitung" |
| 3 | How do you want to write? | Typst, LaTeX | The **same sentence as source** in both, the same page beside it. "Can't be changed later" |
| 4 | How should it look? | Template (pictures), font and size, parts such as list of figures or declaration | The page changes with each click; switched-on parts appear as small pages |
| 5 | How do you cite? | Style picker from §7 | Sentence and list in that style. Left out when the template sets the style |
| 6 | Where is it kept? | Folder, backup to GitHub | What is private, what is backed up, and that history is always on |

- [ ] **Each option has a picture or example, one plain sentence, and whether it can be changed later.** No option is only a
      name. If we can't show or explain one, it doesn't belong here.
- [ ] **Defaults answer everything**: profile (kind, language, university template), the engine from onboarding or the last
      project (G11), and Settings › New projects (Issue 13 §4; until then today's settings). Hint line: "Suggested from your
      profile".
- [ ] **Fast path** (N2): "Create now" is visible from step 2; ⌘↩ works in every step. ↩ = Continue.
- [ ] **Changing an earlier answer keeps the later ones** if they still fit. If not (template doesn't exist for that kind), the
      default is used and the entry on the right is marked "changed".
- [ ] Closing keeps the answers until the app quits; opening again continues there. No "discard?" question.
- [ ] Entry points set answers in advance through `openNewProject(prefill)`: from the gallery, kind, engine and template
      are set and it starts at step 2; onboarding's "Create my project" also. "Import existing project…" stays in step 1.
- [ ] LaTeX and template downloads run in the background as today and never block; the last step shows what is still loading.
- [ ] "English & German" (G12) becomes **main language** + "Abstract also in German", which the Münster template supports.
      Templates without it don't show the option.
- [ ] `CreateProjectParams` gets optional `citation_style`, `body_font`, `body_size`, `parts`, `page_limit`. `scaffold.rs`
      writes them into the same config that Document Settings edits. Nothing set → the same files as 0.9.0.
- [ ] **Live page** (N4): `scaffold_project()` into a scratch folder with sample text, then the engine (as
      `template_preview.rs` does for imported templates). Only the newest choice is rendered; the scratch folder is always
      removed.
- [ ] The old sheet and its deep links (00C, 00C-tex) are replaced, not kept beside the new flow. "Set up LaTeX project"
      (import) stays a sheet: there the files already answer most questions.

## 9. Design (Paper) and docs
- [ ] Artboards, citations: style picker (nothing chosen, IEEE → APA with the change line, LaTeX, set by template) · 08A
      inspector · 03I picker with four hints on one line (Mac and Windows key names) · toast after paste · "printed page"
      field.
- [ ] Artboards, New Project: the six steps · LaTeX still downloading · offline · narrow window (1100 px) · started from the
      gallery.
- [ ] New `--screen` deep links for each; demo data gets one paper with page labels and one with a `pages` range.
- [ ] User docs, `CHANGELOG.md`; move **Quote with the citation** in `ROADMAP.md` when it ships.

## Acceptance criteria
- [ ] In a **Typst** and a **LaTeX Thesis** project: ⌘C in the paper → ⌘V in a chapter gives a compiling quote with the
      right citation and printed page. Same for Q, ⌘↩, drag and notes. Two actions from marked sentence to cited quote.
- [ ] §3 table is an automated test against the real engine, plus one reference list per style (article, book, chapter,
      website, thesis; 1, 2, 3 and 21 authors) compared with the style's published examples. Differences are listed for
      the owner, not hidden.
- [ ] A 3-chapter demo with 20 cited pages: APA → Chicago → APA ends byte-identical.
- [ ] A new project starts in the style from Settings; "Template default" gives the same project as 0.9.0.
- [ ] Someone who doesn't know citation styles finds the right one from a line in a guideline such as "(Miller 2020, 15)"
      without help. Tried with at least three students before release.
- [ ] Every example in the picker is identical to what the engine prints (automated).
- [ ] New Project: with a title typed, ⌘↩ creates it; at most one key more than today. All six steps with the keyboard only.
- [ ] Every combination of kind, engine and template creates a project that compiles, with the chosen style, font and parts
      (automated). What the live page showed is what the project looks like.
- [ ] The page on the right follows a click within 300 ms (Typst, installed). Without engine or network, all steps still work.
- [ ] Copying from a paper and pasting into another app gives clean text without markup.
- [ ] Imported LaTeX with natbib, biblatex and plain BibTeX: each gets its own commands.
- [ ] Checked on macOS, Windows and Linux (clipboard and ⇧↩ / ⇧⌘V / Ctrl+Shift+V).

## Non-goals
AI paraphrasing (separate roadmap item), copying the setup of another project, title-page details in New Project, a citation checker for quote accuracy, a browser extension, a style editor, own
`.csl` files in LaTeX, a different style per chapter, citing into Word.

## Risks
- **Style names promise correctness.** That is why each one is tested against published examples before it gets its label.
- `biblatex-chicago` loads differently from the other styles; if it does not fit the LaTeX Thesis setup, ship LaTeX
  without Chicago and say so.
- Engine updates can change output: the §3 test runs whenever the engine version changes.
- **This is now two pieces of work.** Order: step 1 alone, then 2 and 3, then 4, then 5. New Project needs the picker, not
  the other way round. If time is short, step 5 moves to its own release.
- The live page is the riskiest part: measure a full Typst template in the first days. Over 300 ms → ready-made pictures, and
  live rendering only for the style.
- `StepLayout` belongs to onboarding: move the shared stage out once, don't copy it.
