---
title: "Templates"
description: "Choose a thesis or paper template, see what ships with Paper Writer and import your own."
readingTime: 3
---

# Templates

Open **Templates** in the sidebar to see every installed template. Paper Writer ships with templates for Typst and LaTeX, and you can import your own.

## Pick a template

- In [**New Project**](new-project.md), say what you are writing and choose Typst or LaTeX. The fourth step shows the templates that fit, each as a whole document you can scroll through.
- In a project, open **Document Settings** and use **Template** to switch templates or variants. Paper Writer maps the fields by key and lists any values it cannot carry over before you confirm.
- **Templates** in the sidebar filters by **All**, **Theses** or **Papers**, and by engine: **Any engine**, **Typst** or **LaTeX**.

## What ships with Paper Writer

| Template | Engine | Good for |
|---|---|---|
| **Uni Münster: Master's Thesis**, **Bachelor's Thesis**, **Exposé** | Typst | Theses at the University of Münster |
| **Plain Report** | Typst | Reports, seminar papers and quick starts |
| **Blank Typst** | Typst | One-page letters and documents from scratch |
| **LaTeX Thesis** | LaTeX (LuaLaTeX) | Bachelor's thesis, master's thesis, exposé |
| **ACL Paper** | LaTeX (pdfLaTeX) | Conference papers in two columns |
| **IEEE Conference** | LaTeX (pdfLaTeX) | IEEE-style conference papers |
| **Blank LaTeX** | LaTeX (pdfLaTeX) | Starting from scratch |

The University of Münster template is an **unofficial** community template by Florian Bohlken under the MIT license. It is not endorsed by the university. Check your examination office's requirements before you submit. The label **Unofficial** appears wherever you choose the template.

**Blank Typst** and **Blank LaTeX** start from a single page without a title page, table of contents or chapters. In **Blank Typst** the first page shows the title and a short paragraph you can replace with your own text.

The ACL and IEEE scaffolds only provide the layout. The ACL look-alike style (`twacl.sty`) is written by Paper Writer and licensed MIT. IEEE Conference uses `IEEEtran` from TeX Live.

## What a template sets

A template sets the page layout, fonts, title page, heading styles and citation output. In **Document Settings** you edit the values the template exposes: title, author, degree, supervisors, abstract, document parts, typography and citation style. Every change is written to the project files, so you can also edit them in the editor.

- Typst templates keep their settings in `template.typ`.
- LaTeX templates keep their settings in `settings.tex` or as standard macros in the main file.

## Import your own template

In **Templates**, click **Import template…** or drop a file or folder onto the import tile. Paper Writer accepts:

- a folder with a Typst template (`.typ` files) or a LaTeX template (`.cls` or `.sty` with an example `main.tex`),
- a `.zip` with the same contents,
- a `.typ` or `.cls` file.

The imported template gets its own card with the badge **Imported**. If a required entry file is missing, the import tile explains what is missing; your original folder is never changed. Re-importing the same template replaces the previous version. Use **Show in Finder** to open the templates folder.

## Credits and licenses

Open a template card to see its credit line, such as **by Florian Bohlken · MIT**. Templates keep their own licenses. If you plan to publish a paper with a template, check the template's license and your university's rules.
