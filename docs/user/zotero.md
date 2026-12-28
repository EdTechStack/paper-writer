---
title: "Importing from Zotero"
description: "Bring your Zotero library, collections, PDFs and annotations into Paper Writer."
readingTime: 4
---

# Importing from Zotero

Paper Writer can read a Zotero library directly. Nothing in Zotero is changed or deleted; PDFs are copied into the project.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Import from Zotero

1. Open the **Library** and choose **Import from Zotero…**, or use the **Bring your papers** step during onboarding.
2. Paper Writer looks for `~/Zotero/zotero.sqlite`. If your library is somewhere else, choose the Zotero data folder.
3. Pick the collections you want. The preview shows how many items, PDFs and collections it found before importing.
4. Choose your options: **Import collections as collections** keeps your Zotero folders in the sidebar, and **Import PDF annotations as highlights** brings over your Zotero 7 highlights.
5. Click **Import**. A progress row shows the import; you can keep working.

Better BibTeX cite keys are kept when present, either from the Better BibTeX database or from a `Citation Key:` line in the item's Extra field. Otherwise Paper Writer generates a key from author, year and title. Existing PDFs are copied into the project's library, so Zotero can keep managing its own storage.

Paper Writer copies the Zotero database before reading it. For a very large import, close Zotero if it reports the database as locked and try again.

## BibTeX files

- Drop a `.bib` file into the Library, or choose **Import BibTeX file…** in the **Add Paper** sheet.
- Entries become library papers. Fields Paper Writer does not edit are kept verbatim.
- The project's `refs.bib` is rebuilt from the library. Entries in `refs.bib` that are not in the library stay below the managed marker.

## PDFs and folders

- Drop PDFs or a folder of PDFs into the Library. Subfolders are searched too.
- Metadata is read from the PDF first. DOI and arXiv ids are detected; online lookups fill in title, authors, year and venue.
- Offline, the PDF is still imported with what the file itself contains. Paper Writer retries the lookup later.
- To add a single paper by identifier, press **⇧⌘A** and paste a DOI, an arXiv id, a doi.org link or BibTeX text.

Metadata lookups to Crossref, arXiv, Unpaywall and Semantic Scholar only run when you start an import or fix a paper. They never run in the background on their own.

## LaTeX projects and Overleaf

An existing LaTeX folder or an Overleaf project can also be imported. See [Overleaf import and export](overleaf.md) for zip and git imports, and [LaTeX basics](latex-basics.md) for the setup sheet.

## What arrives in the library

After an import the Library shows the papers, the **Reading** queue is ready, and **Citations** reports missing fields or broken keys. Cite papers with `@` in Typst or `\cite{...}` in LaTeX. See [Citations](citations.md) for keys and `refs.bib`.
