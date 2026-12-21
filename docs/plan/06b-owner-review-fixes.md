# Issue 6b — owner review fixes (2026-12-07)

The owner tried the 6b build. Import, review export and preview work. Three areas did not:
Document Settings for LaTeX documents that are not built on our template, the LaTeX outline (no
Abstract), and chapter clicks in the outline of a new LaTeX Thesis.

Lead branch: `windhoek/orchestrate-issue-06b`. Lands before the 6b PR.

## Owner decisions
- **Document parts of foreign LaTeX** (Overleaf imports, adopted folders, the demo seminar paper):
  *detect + toggle*. Show the parts found in the main file (abstract, contents, list of figures, list of tables,
  appendix, bibliography) with the chapters under "Main text". A click opens the part in the editor. The toggle
  comments its line(s) out with `% ` / back in (keeps text and position; never deletes); a part that is missing
  is inserted at its usual spot. ~~Order stays as written~~ → round 2: written parts are movable (see below).
- **Body font on pdfLaTeX**: *curated list* of TeX font packages, swapping the font package line(s) in the
  preamble; size 10/11/12 pt via the class option. Xe/LuaLaTeX keep the Mac font list (fontspec).
- No new screens: everything reuses the approved 04A rows (fields, parts, typography). No Paper round.

## What was found (lead repro, deep links + scripted clicks)
1. Title/Author/Date of the demo article show as code with "Edit in source": the values hold small TeX
   (`vs.\ `, `\\`, `M\"unster`), which the form treats as code.
2. Document Parts lists only "Main text" (foreign docs map to the Blank LaTeX template, which has no parts).
3. Body font "Latin Modern Roman, 11 pt" is a static template default, not read from the preamble, not changeable.
4. Citations shows "Author–year" although the preamble says `style=numeric` (read from the template default).
5. Header says "Template: Blank LaTeX" and the button "Open settings.tex" — there is no settings.tex.
6. Outline of LaTeX projects has no parts at all (`parts_before`/`parts_after` empty), so no Abstract row, even for
   our LaTeX Thesis whose Document Settings has Abstract on.
7. Chapter click in a new LaTeX Thesis: scripted clicks do switch the editor, but the preview stays where it was
   (often the title page), and the fresh chapters are two identical-looking lines, so the switch is invisible.
   A section click already moves the preview; a chapter click must too (both engines).

## Contract (lead commit)
- `PartFileDto.offset: Option<u32>` — UTF-16 offset of a part inside a shared file (an `abstract` environment in
  `main.tex`). `None` = whole file, open at the top.

## Slices
| slice | owns | does |
|---|---|---|
| `fm-latex` (Rust) | `crates/latex-tools/**`, `crates/templates/src/latex_config.rs`, `templates/latex-blank/**`, `crates/app/src/services/frontmatter.rs` + its tests, `crates/app/src/commands/frontmatter.rs` (no DTO shape changes beyond adding fields if unavoidable — tell the lead) | items 1–6 backend |
| `fm-latex-ui` (UI) | `ui/src/features/frontmatter/**`, `ui/src/features/write/OutlineController.tsx` (+ tests), `ui/src/i18n/en/{write,frontmatter}.ts` keys it adds | item 5 labels, 6 part click with offset, 7 chapter click reveals the page, deep links |

### fm-latex (backend)
1. **Plain text ⇄ simple TeX** in `latex-tools` (`text.rs`): `tex_to_plain(&str) -> Option<String>` understands
   `\ `, `~` (space), `\\` (line break → `\n`), `\&`, `\%`, `\$`, `\#`, `\_`, `\{`, `\}`, `--`/`---`, quotes, and
   accents in both forms (`\"u`, `\"{u}`, `{\"u}`, `\'e`, `` \`e ``, `\^o`, `\~n`, `\c{c}`, `\ss`, `\o`, `\aa`…) plus
   `\textbf{}`-free plain groups. Anything else → `None` (stays code + "Edit in source", as today).
   `plain_to_tex(&str) -> String` writes the reverse (newline → `\\`, existing `escape_text` for specials; keep
   non-ASCII as UTF-8 since `inputenc`/Lua/XeLaTeX accept it). Round-trip tests.
   Form: a field whose value parses becomes `Text` (multiline when it has a line break); `set_field` writes
   `plain_to_tex`. The demo's title/author/date become editable.
2. **Parts of a foreign main file** (`latex-tools`): detect in the document body — `abstract` environment,
   `\tableofcontents`, `\listoffigures`, `\listoftables`, `\appendix` (+ files included after it), bibliography
   (`\printbibliography` or `\bibliography{…}`), each with its byte range and whether it is commented out
   (`% \tableofcontents` counts as present-but-off). Toggle edits: comment/uncomment the lines (an environment =
   every line from `\begin` to `\end`); insert when missing: contents/lists after `\maketitle` (after the abstract
   if there is one), abstract after `\maketitle` with an empty paragraph, bibliography right before
   `\end{document}`. One undoable `doc://patched` edit each.
   Form rows: `FrontMatterRow` with `movable: false`, labels Abstract / Table of contents / List of figures /
   List of tables / Bibliography / Appendix, side before/after by position relative to the first chapter include.
   `latex_set_front_matter` handles foreign docs through these edits (today it errors "has no settings.tex").
   ToC depth: show the depth stepper only when `\setcounter{tocdepth}{n}` is in the preamble (edit it there).
3. **Typography of a foreign preamble**: body font read from the preamble (pdfLaTeX: known font packages —
   `lmodern` → Latin Modern Roman, `newtxtext`/`mathptmx`/`times` → Times, `newpxtext`/`mathpazo`/`palatino` →
   Palatino, `libertinus`/`libertine` → Libertinus Serif, `XCharter`/`charter` → Charter, `sourceserifpro` →
   Source Serif, `baskervald`/`Baskervaldx` → Baskerville, `ebgaramond` → EB Garamond; none → Computer Modern;
   Xe/Lua: `\setmainfont{…}`), options = this curated list on pdfLaTeX (all available in TinyTeX/TeX Live 2026 —
   verify each compiles; drop any that do not), Mac font list on Xe/Lua (as for our template). Setting replaces
   the font package line(s) (or `\setmainfont`), adding `\usepackage[T1]{fontenc}` if missing on pdfLaTeX.
   Size from the class options (`10pt|11pt|12pt`, default 10), edit the option list in place.
   Citation style read from the biblatex `style=` option (and `\bibliographystyle{…}` for BibTeX; read-only there),
   set by editing the option. Fixes item 4.
4. **Badge + path**: the template badge for a foreign document says the class, e.g. "article" / "scrreprt"
   (`FrontMatterForm.template` name = "Own template · article"); `path` stays the main file (UI shows its name).
5. **Outline parts for LaTeX** (`outline_parts` in `frontmatter.rs`): our LaTeX Thesis → the enabled parts that
   have their own file (abstract → `abstract.tex` etc., per language like Typst); foreign docs → the detected,
   enabled abstract (file = main file, `offset` = start of the environment). Contents/lists/bibliography have no
   editable text → not in the outline (same as Typst).
6. Tests: `frontmatter_latex_tests.rs` with the demo seminar main file (fields editable, parts detected, toggle
   round trip, font + size + style set and read back), a real compile of each curated font (skip without
   `TW_TEX_ROOT`), `outline_parts` for LaTeX Thesis + foreign.

### fm-latex-ui (UI)
1. Header: "Open settings.tex" → "Open <file name of form.path>" for LaTeX (`settings.tex` or `main.tex`).
2. Parts with `movable: false` render without drag handles (check the existing row does this; no new styles).
3. Outline: `onPart` opens `file.offset` when set (center + flash like a section). `onChapter` also reveals the
   chapter's page in the preview (same lookup as `onSection`, heading level = top level of the chapter file),
   for Typst and LaTeX.
4. Deep links: `04A-tex-foreign` (Document Settings of the demo seminar paper, Title page + Parts in view),
   `03A-tex-abstract` (Manuscript of the demo seminar paper, Abstract row clicked: main.tex at the abstract).
5. Vitest for 1–3 with `~/ipc/mock`.

## Acceptance
- Demo seminar paper: Title/Author/Date editable (author two lines); Parts show Abstract, Table of contents,
  Main text · 5 chapters, Appendix, Bibliography with working toggles; Body font = Latin Modern Roman, 11 pt,
  switching to Palatino recompiles with Palatino; Citations = Numeric.
- Outline shows Abstract above the chapters (seminar paper and a new LaTeX Thesis); clicking it opens the abstract.
- Clicking any chapter moves editor and preview to it.
- Full checks green; snapshots 04A-tex, 04A-tex-foreign, 03A-tex, 03A-tex-abstract, 04A (Typst regression).

## Round 2 (owner, 2026-12-07)
1. **Chapter bar spans the page before** (Conclusion of the seminar paper): SyncTeX tags the whole output
   routine of a page with the line TeX was reading at shipout (`05-conclusion.tex:1` for page 9), and the last
   lines of a paragraph with the line that ended it (the next file's `\section`). `synctex` now tracks box
   nesting and leaves out boxes that hold other lines (scaffolding of that line) or none of their own (borrowed
   paragraph lines) — unless nothing else is found. Deep link `03A-tex-chapter`.
2. **Foreign parts movable**: `parts::arrange` moves the written parts' lines in the main file (each side as one
   group where its first part stood, else after `\maketitle` / before `\end{document}`). Placement: every part
   may cross the main text except the appendix (`\appendix` before the chapters would letter them all). Parts not written yet stay unmovable
   until switched on.
3. **Appendix + bibliography missing from the Document Settings preview**: LaTeX files without our labels now
   get `part` markers from SyncTeX (first page per enabled part; the appendix via its first included file) and
   `back_matter_page` = first page of the parts after the main text. The spread shows the title page, the
   before-parts' pages and everything from the back matter on; a click on a page finds its part.
4. **Parts on their own page**: open — the article class sets title, abstract and contents on one page by
   design; giving parts their own page changes the document (owner question).
5. **Parts across the main text, shared pages, gap page**: foreign parts move before ⇄ after the main text; a
   preview page holding several parts names and highlights all of them; one empty page stands for the main text.
6. **Editor and preview details**: Document Settings text fields keep what is typed while focused; the LaTeX
   preview text layer is one run per line (drag selects the words under the pointer); the LaTeX sync bar marks the
   paragraph or heading under the cursor, like Typst; a cached Typst package folder without `typst.toml` is
   fetched again.
7. **Typst sync bar on headings**: the heading itself, not its outline entry, and at the text edge like
   paragraphs (templates set the number in their show rule, without the heading's span). Clicks in inline markup
   (`#emph[…]`) mark the whole paragraph.
