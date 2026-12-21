# Fixture: Overleaf thesis export

## Origin

- Layout and class: `report` from the LaTeX base bundle
  (`$TW_TEX_ROOT/texmf-dist/tex/latex/base/report.cls`).
- Structural conventions (root `main.tex`, `chapters/`, `figures/`,
  `references.bib`, biblatex + biber) follow a typical Overleaf project export.
- The prose, the bibliography and both figures were written for this repository.
  They are not copied from a third-party thesis.

## License

LaTeX Project Public License 1.3c (see `LICENSE`). The classes and packages used
are distributed under the LPPL; this fixture is released under the same license.

## Changes

- Assembled a multi-file Overleaf-style project: root file at the project root,
  five chapters included with `\include`, a `figures/` folder with two generated
  PNG diagrams, and a 12-entry `references.bib` (biblatex + biber).
- Added `% !TEX program = pdflatex` so import detects pdfLaTeX from the magic
  comment.
- No third-party source file is modified.
