---
title: "Exporting for submission"
description: "Presets, PDF/A-2b, source bundles, page budgets and milestones."
readingTime: 4
---

# Exporting for submission

Open **Export** in the sidebar or press **⇧⌘E**. The export page shows presets, the page budget and
the last exports of this project.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Presets

The first time you export, three presets are written to `thesis.toml`:

- **University submission** — PDF/A-2b, black links, the signed declaration. The default for
  ⇧⌘E.
- **Supervisor review** — a PDF with changes since the last milestone marked (or since the version
  you pick).
- **Source bundle** — a `.zip` with the Typst or LaTeX sources, figures, bibliography and template.

You can change the format, file name, folder, page range, front-matter numbering and link color for
one export without saving a new preset. Changing a preset in the sheet saves it to the project.

## Formats

| Format | What it is |
|---|---|
| **PDF** | A normal PDF for reading and sharing. |
| **PDF/A-2b** | An archival PDF for submission systems that require PDF/A. Fonts are embedded and the file is validated. |
| **Source bundle (`zip`)** | The project sources, without the git history, caches or exported PDFs. For LaTeX it adds a `latexmkrc` and opens in Overleaf; see [Overleaf import and export](overleaf.md). |

For LaTeX, PDF/A needs **pdfLaTeX** or **LuaLaTeX**. XeLaTeX projects can still export a normal PDF;
the app explains why PDF/A is unavailable instead of producing an invalid file.

## Empty fields

If a field from a block is still empty (`⟦Service period⟧`), the problem list shows **Fill in:
Service period** with **Select Field**, which selects the marker in the text. A PDF export then asks
before it writes anything: each empty field is listed with its line (and its file when they are in
more than one file). **Go to First Field** selects the
first one, **Export Anyway** writes the PDF with the marker in it, and **Cancel** stops the export. A
source bundle is written without asking. In Typst the marker prints as `⟦…⟧`; pdfLaTeX prints it as
`[…]` so the page still builds.

## Page budget

The header shows pages, words, references and chapters. If the project sets a page limit, the budget
compares the compiled pages with it, for example **42 of 80 pages**. This is information, not a hard
stop.

## File name and folder

The file name follows the pattern in **Settings › Export** (default
`{short}_v{version}{-preset}`), for example `Thesis_v24.pdf` for an export saved as a milestone and
`Thesis.pdf` for any other: only a milestone has a version number. `{short}`, `{version}`, `{preset}`,
`{-preset}` and `{date}` are available. The export folder defaults to the project's `exports`
folder; you can pick another folder for one export.

`exports/` is gitignored, so PDFs are not uploaded by GitHub backup.

## Last exports and milestones

Every export is recorded under **Last exports** with its preset, page count, size and whether the
file still exists. **Reveal in Finder** (**Show in Explorer** on Windows) and **Open** are one click away.

You can attach an export to a **milestone**: the sheet offers **Save as milestone** and the next
version number. The PDF is recorded with the milestone, so you can find the exact file you submitted
later. If the file was deleted, History offers to rebuild the PDF from that version.

## After the export

A toast reports the result and validation (`PDF/A-2b validated · 42 pages`). If something failed,
the reason is shown in the toast and in the export row; the last successful file is never replaced
silently.
