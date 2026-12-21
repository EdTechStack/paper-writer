# Issue 6b: LaTeX import, review export, fast preview

> Read `00-overview.md` and `06-latex.md` first. Requires Issue 6 merged. Split from Issue 6 on 2026-12-05
> (owner, gate 1): Issue 6 makes LaTeX work for projects the app creates; 6b adds everything that brings
> existing LaTeX work in, the review/archive exports, and preview speed tuning. Owner decisions D1–D8 of
> `06-latex.md` apply unchanged. Design first: every visible change goes to Paper before code.

## Goal (plain words)
- An existing LaTeX thesis (folder, GitHub repo or **Overleaf** zip/git) opens and compiles without manual setup.
  Until 6b, such folders open read-only (owner decision 2026-12-05).
- History shows a **rendered diff** for LaTeX; export offers **PDF/A** and **Supervisor review** (marked changes)
  for LaTeX too. Until 6b these two export options are simply not shown for LaTeX projects (no "Coming soon").
- The live preview of a long LaTeX document meets the §4 budgets (fast preview via a dumped preamble format).
- "Import LaTeX template" in the Templates gallery.

## 1. Adopting existing LaTeX projects (folder, GitHub, Overleaf)
- [ ] Detection: main file = `% !TEX root` target, else the single file with `\documentclass` + `\begin{document}`
      (several → the user picks in a small sheet); compiler = `% !TEX program`, else `fontspec`/`unicode-math`
      → LuaLaTeX, else pdfLaTeX; bibliography tool = biblatex `backend=` / presence of `\bibliography{}`;
      chapters = the main file's `\include`/`\input` order. Uses `latex-tools::main_file_candidates` and magic
      comments (Issue 6).
- [ ] Writes `thesis.toml` (kind `paper` or `masters-thesis` chosen by the user in the sheet), keeps every
      existing file untouched, adds the generated `.gitignore` entries only if no `.gitignore` exists.
- [ ] Overleaf zip: unpack into a new project folder (zip-slip safe, symlinks refused, size limits). Overleaf git:
      clone via the existing git code with an Overleaf token (Keychain account `overleaf`); no push back to
      Overleaf. "Export for Overleaf" = the source zip (Issue 6).
- [ ] `refs.bib` handling: if the project already has `.bib` files, the library imports their entries (existing
      BibTeX import) and the app-managed `refs.bib` is only created if missing; foreign `.bib` files keep working
      (overview §6.2 foreign-entry rules).
- [ ] The read-only state for foreign LaTeX folders (kept by Issue 6) is replaced by the adopt sheet.
- [ ] Fixtures: three real-world projects checked into `fixtures/latex/` (an Overleaf thesis export, an IEEE
      paper, a KOMA/memoir thesis), each opened via the adopt flow without manual edits; every parity-matrix row
      of `06-latex.md` §1 works on them.

## 2. Templates
- [ ] "Import LaTeX template" (00D) accepts a folder or zip containing a `.cls`/`.sty` + example `main.tex`
      (`templates::import` grows a LaTeX path; today it refuses LaTeX).

## 3. History & export
- [ ] Rendered diff (History) and **Supervisor review** export: `latexdiff --flatten --type=UNDERLINE` between the
      base version and now, compiled with the project's compiler in a scratch build dir. If latexdiff fails on
      exotic markup, fall back to `--math-markup=0` and then to a "changes not marked in this part" note.
      latexdiff is Perl (macOS ships `/usr/bin/perl`; Issues 8/9 check their OS).
- [ ] PDF/A-2b: our templates use `\DocumentMetadata{pdfstandard=a-2b}` (LaTeX kernel ≥ 2022) when the preset asks
      for it; foreign templates get it injected by the export wrapper; the result is validated with the existing
      PDF/A check. pdfLaTeX + LuaLaTeX supported; XeLaTeX shows "PDF/A needs pdfLaTeX or LuaLaTeX".
- [ ] The two export options appear for LaTeX projects once they work.

## 4. Fast preview + performance budgets (add to overview §9)
- [ ] **Fast preview**: the preamble (everything before `\begin{document}`) is dumped into a format file once
      (`mylatexformat`, pdfLaTeX and XeLaTeX) and reused until the preamble changes; LuaLaTeX and any dump failure
      fall back to normal runs.
Reference: the demo LaTeX seminar paper (12 pp) and a 42-page LaTeX version of the demo thesis (fixture only).
| Metric | Budget |
|---|---|
| Keystroke → editor paint | ≤ 8 ms (same as Typst; compiles never touch the input path) |
| Pause → updated preview, 42 pp, fast preview on | p50 ≤ 1.2 s, p95 ≤ 2.5 s (M1 Pro) |
| Cold full build, 42 pp, packages installed | ≤ 8 s (UI shows the cached last PDF meanwhile) |
| Changed page swap after build | ≤ 1 frame after decode; unchanged pages not re-rendered |
| Idle CPU with a LaTeX project open | 0 % (no TeX process alive when idle) |
Measured in the PR with numbers; `bench.yml` gets a LaTeX compile bench (label `perf` / manual, per Issue 6 §0.1).

## 5. Design in Paper (before UI code)
Overleaf import sheet (zip / git URL + token), adopt-folder sheet (main file + compiler + kind pick), History
rendered diff for a LaTeX chapter, Export sheet with PDF/A + Supervisor review for LaTeX.

## Acceptance criteria
- [ ] Owner approved the plan, the Paper designs and the result in the app.
- [ ] The three `fixtures/latex/` projects open via adopt and every parity row works on them.
- [ ] A fresh macOS user account: import an Overleaf zip → write with live preview → export PDF/A → Supervisor
      review with marked changes.
- [ ] §4 budgets met with numbers in the PR. Typst budgets unchanged.
- [ ] Rust + UI checks from `CLAUDE.md` pass; CI green.
