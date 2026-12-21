# Fixture: IEEEtran conference paper

## Origin

- Class: `IEEEtran.cls`
  (`$TW_TEX_ROOT/texmf-dist/tex/latex/ieeetran/IEEEtran.cls`).
- Bibliography style: `IEEEtran.bst`
  (`$TW_TEX_ROOT/texmf-dist/bibtex/bst/ieeetran/IEEEtran.bst`).
- The paper follows the conference layout documented by the class. The prose,
  the bibliography and the figure were written for this repository; the
  official `bare_conf.tex` sample is not part of this TeX installation.

## License

LaTeX Project Public License 1.3c (see `LICENSE`). The class and bibliography
style are distributed under the LPPL; this fixture is released under the same
license.

## Changes

- Assembled a two-file paper: `main.tex` plus one `\input` section
  (`sections/method.tex`), a generated PNG latency chart and a 12-entry
  `references.bib`.
- Uses classic BibTeX (`\bibliographystyle{IEEEtran}` +
  `\bibliography{references}`), not biblatex, so the BibTeX import path is
  covered.
- No third-party source file is modified.
