---
title: "Notes and highlights"
description: "Write notes beside papers, highlight passages in four colours and quote them in your manuscript."
readingTime: 4
---

# Notes and highlights

Highlights mark passages in a paper. Notes turn those passages and your own reading into something you can write with. Both live in the project and are included in History and GitHub backup.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Highlights

Select text in the reader and pick a colour:

- **Yellow** for the main claim,
- **Green** for methods or evidence you agree with,
- **Blue** for definitions and terms,
- **Pink** for something to question.

Press **1**–**4** to apply a colour without the pill. Hover or click a highlight to change its colour, delete it, or choose **Quote in Chapter**.

Open the **Highlights** tab in the reader to see all highlights of a paper. They are grouped by page, with the section name, the quote in serif type, an optional note, the cite key and where you used it. Filter by **All**, a colour, **With notes**, or sort **By page**, **By date** or **By colour**. Click **p. 2 ↗** to jump back to the passage. Edit a highlight's note inline; changes save as you type.

An **Area highlight** marks a figure, equation or table as an image region. Use **Area** in the reader toolbar and drag a rectangle.

## Paper notes

Select a paper in the reader or library to open its **Paper note**.

- **Headline** — a short title for what this paper means to you, for example `RAG — what I take from it`.
- **Summary** — your own summary of the paper.
- **Open questions** — a checklist. Add a question with **Enter**; tick it off when it is answered.
- **Relevance** — **Core reference**, **Supporting** or **Background**.
- **Used in** — the chapters and sections where the paper is cited or quoted.
- **Cite as** — the cite key with a copy button.

Paper notes autosave. Every paper also keeps its highlights and margin notes in the same place, so moving a paper to another Mac brings them along.

## Notes view

Open **Notes** in the sidebar. The list groups notes by **Pinned**, **This week** and **Earlier**. Use the filters **All**, **On papers**, **Ideas** and **Supervisor** to focus, and **Search notes…** to filter live. Search highlights matches in the note body and jumps between them with **↩** and **⇧↩**.

Click **+ New Note** to start a note. The editor is live-preview Markdown:

- `#` headings, **bold**, *italic*, lists and quotes render as you type.
- Task checkboxes work with the mouse or space.
- Type `@` to cite a paper. A citation becomes a blue chip; hover it to open the paper.
- Type `[[` to link to another note. A link becomes a blue chip; **⌘-click** opens the note.
- Start a line with `>` and insert a highlight to keep the quote with its paper, page and colour bar.
- Drag a highlight from the reader into a note to quote it.

The footer shows **Linked from**: other notes that link to this note, and manuscript lines that anchor to it, such as `03-retrieval.typ:42`. Click a link to jump there. If a note is linked to a manuscript line, the **Notes** pane beside the editor follows your cursor.

Press **⌥⌘N** from anywhere to create a note. **Pin** keeps important notes at the top. Note actions include **Copy link**, **Export .md** and **Delete**.

## Copy a sentence and paste it with its citation

Select a sentence in the reader and press **⌘C**. Paper Writer copies clean plain text (line breaks and hyphenated word breaks are joined) and remembers where it came from until the app restarts.

Click into the manuscript and press **⌘V**. If the clipboard still holds that sentence, it arrives as a quote with its citation and printed page, made for the document's engine and style. A passage of 40 words or more becomes a block quote; double quotes inside a shorter quote become single ones. The insertion is one undo step, the highlight is saved in the paper, and the toast says **Quoted from … · Paste as plain text**. The action replaces exactly what was inserted with the plain sentence; if you changed that text in the meantime, it does nothing and says so.

Paste as plain text everywhere else, or always with **⇧⌘V** (**Ctrl+Shift+V**): code, math, comments, cite commands, the LaTeX preamble, title fields, search fields and other apps. A copied area highlight pastes only its citation with its page. If the paper belongs to another project, Paper Writer asks first: **Add to this project's library** adds the paper so the citation resolves, **Paste text only** inserts the sentence without a citation, and **Esc** cancels.

Pasting into a note (main window or Notes window) uses the note's own quote format with the paper and page. The quote block ends with the paper's cite key and page, for example `> — @khan2018, p. 4`; **Insert quote** in the note uses that key and page again and leaves the source line out of the quoted text. The Notes window receives the copied source from the main window, so the same paste works there. The copied source lives in memory only; after a restart the clipboard is plain text.

## Quote a highlight in the manuscript

With a highlight selected, choose **Quote in Chapter** or press **Q**. Paper Writer inserts a quote into the open chapter at your last cursor:

- short passages become an inline quote with the citation and page,
- passages of 40 words or more become a block quote with attribution,
- the highlight records where it was used, and the underline shows up in the reader and the Notes pane.

The text fits the document: Typst gets `@key[…]`, LaTeX gets the right citation command (`\autocite` with biblatex, `\citep` with natbib, `\cite` with plain BibTeX). LaTeX quotes use `\enquote{…}` when csquotes is loaded, otherwise TeX quotes; block quotes use the `quote` environment. Pages follow the document language and style. Dragging a highlight, or pressing **⌘C** in **Highlights**, copies the same text.

Every insertion shows an undo toast. If the editor is visible, it scrolls to and flashes the inserted text.

## Where notes live

Each note is a Markdown file under `notes/`, with frontmatter for its title, pin, project links and anchors. Highlights and paper notes are stored with the paper under `library/papers/`. Everything is plain text and versioned by project History. See [Library and reader](library-and-reader.md) for the reader tools.
