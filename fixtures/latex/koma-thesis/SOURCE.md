# Fixture: KOMA-Script thesis

## Origin

- Class: `scrreprt` from KOMA-Script
  (`$TW_TEX_ROOT/texmf-dist/tex/latex/koma-script/scrreprt.cls`).
- Example structure adapted from the KOMA-Script example document
  (`$TW_TEX_ROOT/texmf-dist/doc/latex/koma-script/examples/book-remarkbox-nopatch-en.tex`):
  chapter files, a table of contents and a figure.
- The prose, the bibliography and the figure were written for this repository.

## License

LaTeX Project Public License 1.3c (see `LICENSE`). KOMA-Script is distributed
under the LPPL; this fixture is released under the same license.

## Changes

- Assembled a multi-file thesis: `main.tex` with four `\include` chapters, a
  generated PNG pipeline figure and a 12-entry `references.bib`.
- Uses `fontspec`, so import detects LuaLaTeX (no `% !TEX program` comment).
- Adds `titlepage-test.tex`, a standalone scrartcl document with its own
  `\documentclass` and `\begin{document}`. This deliberately gives the project
  several main-file candidates; `main.tex` stays the default pick.
- No third-party source file is modified.
