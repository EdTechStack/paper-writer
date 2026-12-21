# bench-thesis

Benchmark fixture for the LaTeX fast-preview numbers (Issue 6b §4): a 42-page
pdfLaTeX thesis with biblatex/biber, six included chapters, a table and real
citations. The repeated prose block keeps the fixture small while giving the
compiler a realistic page count.

`refs.bib` is the demo library fixture (project-authored test data). The text is
written for this repository; no third-party content.

Run it with `cargo bench -p latex-host --bench preview` and `TW_TEX_ROOT` set.
