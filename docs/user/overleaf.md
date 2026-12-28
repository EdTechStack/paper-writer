---
title: "Overleaf import and export"
description: "Bring an Overleaf project to Paper Writer as a copy, and send a LaTeX project back to Overleaf as a source zip."
readingTime: 4
---

# Overleaf import and export

Paper Writer can bring an Overleaf project to your Mac and can write an Overleaf-ready source bundle. There is no live sync and nothing is pushed back to Overleaf.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Import from Overleaf

Choose **File › Import from Overleaf…**, or click **Overleaf** on the projects page or in the New Project sheet.

### Zip file

1. In Overleaf, open **Menu › Download › Source** to download the project as a zip.
2. In Paper Writer, stay on the **Zip file** tab and drop the zip onto the sheet or click **Choose File…**.
3. Paper Writer unpacks the zip into a new folder under `~/Thesis`, then shows the **Set up LaTeX project** sheet.

### Git link

Git import needs an Overleaf plan with Git integration. On the free plan use the zip.

1. In Overleaf, copy the project's Git URL, which starts with `https://git.overleaf.com/`.
2. In Paper Writer, open the **Git link** tab, paste the URL and get a token from **Where do I find it?** (Overleaf › Account Settings › Git integration).
3. Paste the token. Turn **Remember token in Keychain** on to save it; otherwise it is forgotten when the sheet closes.
4. Click **Import**. Paper Writer clones the project into `~/Thesis`.

The import is a copy. Your Overleaf project stays as it is, and later changes in Paper Writer do not go back to Overleaf. If you cancel an import, the half-copied folder is removed.

## The Set up sheet

After the copy finishes, Paper Writer opens **Set up** and shows what it detected:

- the **main file** (`main.tex`, a `% !TEX root` comment or the first candidate),
- the **compiler** (pdfLaTeX, XeLaTeX or LuaLaTeX, from the magic comment or `fontspec`),
- the **bibliography tool** (BibTeX or Biber),
- the **chapter files** in `\include` or `\input` order,
- the `.bib` files and how many references they contain,
- the project kind and title.

Check the values, change anything that is wrong and confirm. Paper Writer writes `thesis.toml`, a `.gitignore` and the first git commit, then opens the project. The folder stays in `~/Thesis` and keeps its own class and packages. See [LaTeX basics](latex-basics.md) for compiling and the [Troubleshooting](troubleshooting.md) page for compiler problems.

## An existing LaTeX folder

Choose **File › Open…** and pick any folder with a `.tex` main file. Paper Writer runs the same detection and registers the folder where it is; nothing is copied. It adds `thesis.toml` and git history so History works from then on.

## Export for Overleaf

Open **Export** (⇧⌘E) and choose the **Source bundle** preset with the `.zip` format. For a LaTeX project the bundle is Overleaf-ready:

- it contains the main file, chapters, figures, `.bib`, classes and styles,
- it leaves out build products (`aux`, `log`, `bbl`, `synctex`, …), `.thesis/`, `exports/`, `.git/` and `library/pdf/`,
- it adds a `latexmkrc` pinned to the project's compiler and bibliography tool.

Upload the zip to Overleaf with **New Project › Upload Project** (or import it as a new project). The PDF and PDF/A-2b formats are for submission; see [Exporting for submission](exporting.md) for presets, page budgets and milestones.

For a Typst project the source bundle contains the Typst sources, figures, bibliography and template. It is a normal Typst project; Overleaf imports LaTeX only.
