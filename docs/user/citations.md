---
title: "Citations"
description: "Cite papers with @, keep refs.bib in sync and fix missing fields in the Citations view."
readingTime: 4
---

# Citations

Paper Writer keeps your citations tied to your library. Each paper has a cite key, `refs.bib` stays in sync automatically, and the **Citations** view shows what is missing before you submit.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Cite a paper

In **Manuscript**, type `@` and the first letters of an author, title or key. A list of papers from your library appears.

- Press **↩** to insert `@key`.
- Press **⌥↩** to insert a page reference such as `@key[p. 4]` (on Windows and Linux `Alt+Enter`; “with page” shortens to “page”).
- Press **⌘↩** to pick a highlight and insert it as a quote (**Ctrl+Enter** on Windows and Linux).
- Press **⇧↩** to cite inside the sentence, for example `#cite(<key>, form: "prose")`, `\textcite{key}` with biblatex or `\citet{key}` with natbib (**Shift+Enter** on Windows and Linux). This reads as “Khan (2018)”. Plain BibTeX has no command for a name in the sentence, so there is no fourth hint and **⇧↩** does nothing.
- With a paper highlighted in the list, **Open** shows the paper in the reader.

The footer of the picker shows the key hints for the selected row, using the key names of your computer. The picker never inserts a key that does not resolve: if a copied quote is from a paper in another project's library, add it to this project first.

LaTeX projects get the command your document actually uses: `\autocite{key}` with biblatex, `\citep{key}` with natbib, and `\cite{key}` with plain BibTeX. Pages are written the way the style expects: biblatex takes the bare number (it adds “p.” or “S.” itself, in the document language), while natbib and plain BibTeX take the labelled or bare page the style asks for, such as `p. 4` / `p. 4–5` in English and `S. 4` in German.

A short passage stays in your sentence, in quotation marks: `#quote[…]` in Typst; in LaTeX `\enquote{…}` when the document loads csquotes, otherwise TeX quotes. A passage of 40 words or more is set apart as a block quote (`#quote(block: true)[…]` in Typst, the `quote` environment in LaTeX). Double quotes inside an inline quote become single ones.

Typing `@` in LaTeX works the same way: the same library group and key hints appear, with the citation command of the document's bibliography package. In plain BibTeX the picker shows three hints; biblatex and natbib add **⇧↩** for a citation inside the sentence.

Copying a sentence in the reader and pressing **⌘V** in the manuscript inserts a quote with its citation and printed page; see [Notes and highlights](notes-and-highlights.md#copy-a-sentence-and-paste-it-with-its-citation).

The preview uses the real reference from your library, so a typo in a key shows up as an unresolved citation right away.

## Cite keys

New keys follow the pattern `{author}{year}{shorttitle}`, for example `@abernathy2020selecting`. The first author's family name is lowercased and folded (`ü` becomes `u`), the year is added and then the first significant word of the title. Collisions get `b`, `c` and so on.

Imported keys from BibTeX, Zotero or Better BibTeX are kept as they are. To rename a key, click the pencil next to it, change it and confirm. Paper Writer renames the paper file, updates `refs.bib` and offers to update every citation in the manuscript.

You can change the default pattern and keep refs.bib in sync in **Settings › Citations & library**. **Citation autocomplete** and **Show cite key under paper titles** are under **Settings › Editor**. The **Citation style** for new projects is under **Settings › New projects**: **Template default** keeps the style your template sets (for example IEEE in Plain Report or author–year in LaTeX Thesis). Once a project exists, its style lives in **Document Settings**.

## Choose the citation style

One document has one citation style. Open **Document Settings** and click the **Citations** row. The sheet shows the styles your engine can print beside a full sample page: a short citation, one with several authors, a long quote and the list at the end. Point at a style, or move with the arrow keys, to see its page. Click a style or press **↩** to use it at once.

- The footer says what changes before you choose. The list is laid out in the new style, and recognised page texts (`p. 4`, `pp. 4–5`, `S. 4`, `4`, `4–5`) are rewritten when the style writes pages differently. A small package is installed first for LaTeX styles that need one.
- The heading **Names in the text**, **Numbers** and **Footnotes** groups the styles. The coloured words **Who**, **Year** and **Page** have their own underline too, so the parts are readable without colour.
- **Undo** in the toast restores the previous style and every page number it changed. Text typed after the change is never overwritten; places that could not be restored are listed and open at their line in the editor.
- Pages left as they were are listed from the toast. Each one opens its line.
- Typst projects can add your university's `.csl` file with **Add your university's style file**. The file is checked first; a bad or dependent file changes nothing and says why. A good file is copied into `styles/` and selected.
- When a publisher template sets the style (ACL, IEEE Conference), the same sheet is read-only and says so.
- LaTeX projects offer only styles LaTeX can print (no Harvard). If a package cannot be installed offline, the style stays unchanged and the sheet says why; **Try Again** runs the same choice.
- The same picker is used for **New Project** and for the default style in **Settings › New projects** (first row **Template default**).

The Citations inspector shows entries in the document's style. It has no style control of its own; change the style in **Document Settings**.

## refs.bib stays in sync

`refs.bib` contains every paper in the project's library, so any key you type can compile; Typst prints only the entries you cite. Paper Writer writes `refs.bib` automatically after a short pause.

- Edit a paper's details in the library or **Edit Entry** and `refs.bib` is updated.
- Edit `refs.bib` by hand and the changed fields flow back into the library.
- Entries below the `% Managed by Paper Writer` marker stay untouched. They appear in **Citations** as **Not in library** with an **Add** action.

## Citations view

Open **Citations** in the sidebar. The header shows how many references are cited, uncited and need attention. Use the filters **All**, **Cited**, **Uncited** and **Needs fix** to focus.

| Status | Meaning | What fixes it |
|---|---|---|
| **Complete** | All required fields are present | Nothing to do |
| **Missing DOI** | An article or conference paper has no DOI or arXiv id | **Fetch from Crossref** or **Edit Entry** |
| **Missing pages** | A journal or conference entry has no page range | **Edit Entry** or fetch from Crossref |
| **Key not found** | The manuscript cites a key that is not in `refs.bib` | **Did you mean …?** or add the paper |
| **Not in library** | The key exists only in `refs.bib` | **Add** copies it into the library |
| **Duplicate** | Two entries share a DOI | **Merge** keeps one paper |

Select a reference to open the inspector. It shows the formatted entry in the document's style, where the paper is used in your chapters and notes, and the raw **BibTeX** block with **Copy**. Use **Open Paper** to jump to the PDF or **Edit Entry** to change the fields in a form. Conference and journal entries validate the fields you change.

## Where the data lives

Each paper is a file under `library/papers/<cite-key>.toml`. The bibliography is `refs.bib` at the project root. Both are plain files in the project folder and are backed up with GitHub backup. See [Importing from Zotero](zotero.md) for bringing in existing keys and [Exporting for submission](exporting.md) for the final PDF.
