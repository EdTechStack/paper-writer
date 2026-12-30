---
title: "Library and reader"
description: "Add papers, organise them in collections, read PDFs and keep every highlight in place."
readingTime: 5
---

# Library and reader

The **Library** holds every paper in a project. Open a paper in the **Reader** to read it, highlight passages and write notes beside the page.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Add papers

You can add a paper in several ways:

- **Drop PDFs** onto the library window. Drop a folder and its subfolders are searched too.
- **Paste** a DOI, an arXiv link, a doi.org link, BibTeX text or a PDF from Finder. Press **⌘V** in the library.
- Click **+ Add Paper** and paste a DOI, arXiv link, DOI link or title. Paper Writer looks it up, finds an open-access PDF when one exists and shows the result before you add it. Press **⌘↩** to add.
- Use **Import BibTeX file…**, **Choose PDFs…** or **Import from Zotero…** from the Add Paper sheet.
- Save the paper you are looking at in Chrome, Edge or Search with the browser extension. See [Save papers from your browser](browser.md).
- Press **⇧⌘A** anywhere to open **Add Paper** quickly.

Metadata is read from the PDF first. DOI and arXiv ids are detected; online lookups to Crossref, arXiv, Unpaywall and Semantic Scholar fill in title, authors, year, venue and pages. Lookups only run when you start an import or fix a paper, never in the background. Offline, the PDF is added with what the file contains and Paper Writer looks it up again later.

A paper has a **cite key**, a collection and an optional PDF. The **To Read** collection feeds the reading queue. You can edit details, add a PDF, rename the cite key or merge duplicates from the paper's inspector.

## Organise the library

The table shows title, cite key, authors, venue, year, reading progress and the chapters that cite the paper. Click a header to sort. Use **Filter** to switch between **All**, **Unread**, **Annotated** and **Cited**, and **Grid view** for cover cards.

- **Search** the library with **⌘F**. Results update while you type. Scope chips restrict the search to **Title**, **Authors**, **Abstract** or **Highlights**. Click **Clear** or press **Esc** to reset.
- **Collections** appear in the sidebar. Drag papers onto a collection, or use **Add to collection** on the selection bar. Create a collection with **+ New collection**, rename it, change its colour or delete it from the context menu.
- Select rows with click, **⌘-click** or **⇧-click**. **⌘A** selects all, arrow keys move the selection and **Space** opens Quick Look. **Enter** opens the reader.
- With two or more papers selected, the floating bar lets you **Cite** them in the open chapter, **Add to collection** or **Export BibTeX**.
- **⌫** removes selected papers. An undo toast appears instead of a confirmation dialog.

The **Inspector** on the right shows the first page, cite key, collection, page count, reading progress and the first highlights and notes. **Open Paper** opens the reader; **Cite in Chapter** inserts the keys at your last cursor.

## Reading queue

**Reading** collects the **To Read** collection in one place.

- **In progress** lists papers you have opened, most recent first, with page progress and **Continue**.
- **Up next** lists papers in **To Read**. Drag rows to change the order; the order is saved to the paper.
- The inspector shows how long you read and where you stopped. **Continue on page 4** opens the reader at your last page.

Reading progress is stored in the paper's file. The **Highlights** tab in the reader and the separate **Highlights** view show everything you marked.

## The reader

Open a paper with **Enter** or **Open Paper**. The reader replaces the project window until you close it.

- **Left panel: paper note.** Edit the headline, summary, open questions, relevance and cite key. See which chapters use the paper. Everything saves as you type.
- **Center: the PDF.** Scroll or use **←** and **→** / **Page Up** and **Page Down** to change pages. **⌘+** and **⌘−** zoom, **⌘0** fits the width and **G** jumps to a page. **⌘F** finds text in the paper.
- **Right panel: margin notes.** Highlights and notes for the visible page line up beside the passage with dashed leader lines. Each card shows the page, section, note, cite key and where you used it.
- **Toolbar tools:** **Select**, **Highlight**, **Comment** and **Area**. Use the **Paper** and **Highlights** tabs to switch between the PDF and the highlight list. **Cite** inserts the key in the open chapter.

Select text with **Select** or **Highlight** to open the selection pill. Pick one of the four highlight colours (yellow, green, blue, pink), choose **Add note** or send the quote to the manuscript with **Quote in Chapter 3**. The shortcuts **1**–**4**, **N** and **Q** do the same. With **Comment**, drag over a paragraph or a section to add a section note. **Area** marks a rectangle on figures and equations.

## When a PDF is missing

PDFs are content-addressed and stored in the project's `library/pdf` folder. They are left out of GitHub backup because they can be large or restricted. If a paper on another Mac has no PDF yet, the reader offers **Download missing PDFs** when an open-access copy is available, or **Attach PDF…** when you have the file.

If the PDF version changes, Paper Writer places highlights by their text. The reader tells you when a highlight no longer matches the page. A scanned PDF without a text layer can still be highlighted as an area.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| **⌘F** | Search the library |
| **⌘A** | Select all papers |
| **Space** | Quick Look in the library |
| **Enter** | Open in the reader |
| **⌘V** | Paste a DOI, arXiv link, BibTeX or PDF |
| **⌘+** / **⌘−** / **⌘0** | Zoom the PDF |
| **⌘F** in reader | Find in the paper |
| **G** in reader | Go to page |
| **←** / **→** | Previous or next page |
| **1**–**4** | Highlight in yellow, green, blue or pink |
| **N** | Add a note to the selection |
| **Q** | Quote in the open chapter |

See [Notes and highlights](notes-and-highlights.md) for the writing side of the reader.
