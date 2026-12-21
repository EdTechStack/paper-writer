# Issue 6: LaTeX, a first-class second engine

> Read `00-overview.md` first. Requires Issues 1–5b merged. Added 2026-12-05 (owner): after this issue, a LaTeX
> project works as well as a Typst project in every screen. Then Issue 7 (open source + first release on macOS),
> Issue 8 (Windows), Issue 9 (Linux). Development and review happen on macOS; Issues 8/9 verify LaTeX on their OS.
> Design first: every visible change goes to Paper and gets the owner's approval before code (§11).
>
> **Split (owner, 2026-12-05, gate 1):** Issue 6 = LaTeX for projects the app creates. Moved to
> `06b-latex-import-review.md`: adopting existing folders/GitHub/Overleaf (§3.4), "Import LaTeX template",
> latexdiff rendered diff + Supervisor review and PDF/A (§7), fast preview via a dumped preamble (§3.2) and the
> §9 budgets/bench. Until 6b: foreign LaTeX folders open read-only as today; Export for LaTeX shows PDF +
> Source zip only (PDF/A and Supervisor review not shown, no "Coming soon"); History shows the source diff.
> D1–D8 approved as recommended (2026-12-05). Moved items below are marked **→ 6b**.

## Goal (plain words)
Today LaTeX is greyed out everywhere ("Coming soon") and a LaTeX project opens read-only. After this issue:
- A student picks **Typst or LaTeX** in onboarding, in the New Project sheet and in the Templates gallery. Nothing
  says "Coming soon" anymore.
- A LaTeX project gets the **same app**: editor with highlighting and completion, live preview beside the text
  (click a word in the preview → the cursor jumps to the source, and back), errors in plain words with fixes,
  outline with progress, Document Settings form, `@` to cite from the library, notes beside the text, word counts,
  spell check, history with rendered diff, export (PDF, PDF/A, supervisor review with marked changes, source zip),
  GitHub backup.
- **→ 6b:** An existing LaTeX thesis (folder, GitHub repo or **Overleaf** zip/git) opens and compiles without manual setup.
- LaTeX is downloaded on demand like Typst. Missing LaTeX packages install themselves while you write.
- Typst keeps working exactly as before. Nothing in a Typst project changes.

## Owner decisions to confirm at gate 1 (recommendation first)
| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| D1 | Which LaTeX does the app install? | **Managed TeX Live** (a small TeX Live based on TinyTeX, ~100 MB download, grows as packages install) as a signed component, **plus** "Use my own TeX installation" (MacTeX / TeX Live / MiKTeX) in Settings for people who already have one. | Real TeX Live = same results as Overleaf and the examination office's machines: pdfLaTeX, XeLaTeX, LuaLaTeX, biber, BibTeX, makeindex, latexdiff all work. **Rejected: Tectonic** (small, Rust, but XeTeX only: no pdfLaTeX/LuaLaTeX, which most Overleaf projects and many university templates use; biber is an extra version-coupled binary; bundle hosting has been fragile). Rejected: requiring MacTeX (4–8 GB, against "small by default"). |
| D2 | Compiler per project | **pdfLaTeX** default for imported projects, **LuaLaTeX** for our new templates (Unicode + system fonts), XeLaTeX selectable. Auto-detected on import (§3.4). Changeable in Document Settings › Compiler. | Matches Overleaf defaults on import; LuaLaTeX is the LaTeX team's recommended engine for new documents. |
| D3 | Live preview speed | Typst stays "compile on every keystroke". LaTeX compiles **as soon as you pause** (adaptive, ~300–600 ms) with a fast draft build; the full build (bibliography, cross-references) follows on longer pauses. The last good preview stays on screen; never a flash, never a blocked editor. | A 40-page LaTeX thesis takes 0.5–3 s per run; per-keystroke is physically impossible. Budgets in §9. |
| D4 | Which LaTeX templates ship | **LaTeX Thesis** (our own, LuaLaTeX, full Document Settings incl. Document Parts, EN/DE), **ACL Paper**, **IEEE Conference** (already listed as Coming soon), **Blank LaTeX document**. A University of Münster LaTeX template only if a permissively licensed one exists (agent researches at kickoff; never ship one with unclear license). | The gallery already shows ACL + IEEE; the Münster Typst template stays the default for Münster students. |
| D5 | Citing in LaTeX | Typing `@` opens the same grouped picker as in Typst and inserts the right command for the project: `\autocite{key}` (biblatex), `\citep{key}` (natbib) or `\cite{key}`. Typing inside `\cite{…}` also completes keys. `@` opens the picker only in prose (not in math, verbatim, command names or `\makeatletter` code); Esc keeps a literal `@`. | Keeps the app's one way to cite; produces normal LaTeX. |
| D6 | Overleaf | Import from an Overleaf **zip** (works for everyone) or Overleaf **git URL** (paid Overleaf plans; token stored in Keychain). One-time import, no live two-way sync. "Export for Overleaf" = the source zip. | Two-way sync with Overleaf is a separate product; GitHub stays the backup. |
| D7 | Shell escape (`\write18`, e.g. `minted`) | **Off.** Per-project opt-in in Document Settings › Compiler with a plain warning ("Lets this document run programs on your Mac. Only turn on for documents you trust."). | Projects come from Overleaf/GitHub/strangers; shell escape runs arbitrary programs. |
| D8 | Out of scope | Typst ⇄ LaTeX conversion, mixed Typst+LaTeX projects, live Overleaf sync, ConTeXt/plain TeX, collaborative editing. | Keep the issue finishable. |

---

## 0. Before anything else
### 0.1 CI diet (the repo is still private: GitHub Actions minutes are limited)
The private repo has a small monthly Actions allowance (about $12 on the Free plan; macOS runners cost
~$0.062/min, Windows ~$0.010, Linux ~$0.006). It already ran out: since late November runs fail with "spending
limit needs to be increased". Measured: a CI run is 12–22 min on macOS (~$0.75–1.40), the nightly bench 12–17 min
(~$25–30/month alone). Agents run the full checks locally before every merge anyway, so CI is the safety net and
must stay cheap until Issue 7 makes the repo public (then standard runners are free):
- [ ] `bench.yml`: remove the nightly `schedule`; run only on PR label `perf` or by hand (re-enabled in Issue 7).
- [ ] `ci.yml`: run on `pull_request` only for **non-draft** PRs (`types: [opened, synchronize, reopened,
      ready_for_review]` + `if: !github.event.pull_request.draft`) and on `workflow_dispatch`; drop the extra run
      on `push: main` (the merged PR was already tested).
- [ ] Skip CI when only docs/plans change (`docs/**`, `**/*.md`, `.claude/**`) via a small `changes` job
      (`dorny/paths-filter`) instead of `paths-ignore`, so a required check never hangs once rulesets exist.
- [ ] Release build + DMG + size check only on PR label `ci: full`, on `workflow_dispatch` and on tags (not on
      every PR); every PR still gets fmt, clippy, tests, bindings check and UI checks.
- [ ] Cheap jobs to Linux (`ubuntu-latest`, ~10× cheaper than macOS): `cargo fmt --check`, UI typecheck/lint/test
      and the bindings-staleness check if it builds there; macOS keeps clippy + `cargo test` (+ release build when
      asked).
- [ ] Keep `cancel-in-progress`, `Swatinem/rust-cache`, and set `timeout-minutes` tight (fail fast, not 90 min).
- [ ] Spending limit stays at $0 (no surprise bills; a blocked run is better than a bill).
Target: ≤ 15 macOS minutes per PR, docs-only PRs free, no scheduled macOS jobs while private.
### 0.2 Green CI and the parity matrix
- [ ] **Fix the red CI on `main`** (pre-existing since PR #17): 10 `vcs` git tests fail on the runner with
      "src refspec 'refs/heads/main' does not match" (runner git default branch / version). Make the tests set the
      initial branch explicitly (`git2::RepositoryInitOptions::initial_head("main")`) or configure it in the test
      helper. CI must be green before LaTeX work merges, because Issues 7–9 extend the same workflow.
- [ ] Read the parity matrix (§1). Every row is an acceptance item.

## 1. Parity matrix (every Typst feature → its LaTeX behaviour)
| Area | Typst today | LaTeX after this issue |
|---|---|---|
| Onboarding 11C/11D/11G | Typst only | LaTeX / Both selectable; 11D installs the LaTeX component (with size) next to or instead of Typst; 11G lists it |
| New Project 00C | engine radio, LaTeX disabled | LaTeX enabled; template list filtered by engine; default template per kind (§5) |
| Templates 00D | LaTeX cards Coming soon | real LaTeX cards with previews; "Import LaTeX template" (.zip / .cls folder) |
| Projects home / switcher / ⌘K | LaTeX badge + read-only | badge "LaTeX" like "Typst"; thumbnail = first page of the last build |
| Open folder / GitHub repo / Overleaf | read-only for LaTeX | adopt: detect main file + compiler + bibliography tool, write `thesis.toml` (§3.4) |
| Editor (03A) | typst-syntax highlighting, completion, tooltips, go to definition | LaTeX highlighting, folding, bracket matching, `\begin{x}` auto-closes `\end{x}`, ⌘/ toggles `%`, completion (commands, environments, `\ref{`/`\eqref{` labels, cite keys, file paths in `\input{`/`\include{`/`\includegraphics{`, packages in `\usepackage{`), hover for cite/ref, go to definition (`\ref`→`\label`, `\input`→file, macro→`\newcommand`) |
| Diagnostics (03E) | humanized compiler errors + quick fixes | TeX log parsed into the same diagnostics (file, line, message, humanized), same error card; quick fixes: unknown cite key → Add paper; missing package → install; missing file → create/locate; undefined control sequence → "Did you mean …" for close commands |
| Preview pane / window (03A, 03C, 03G) | SVG pages, changed pages only, selectable text, click ↔ source | PDF pages rendered as PNG tiles at device scale, only changed pages re-rendered, selectable text (PDF text layer), click → source and cursor → preview via **SyncTeX**, same pill, zoom, window |
| Outline sidebar | `= Heading` per chapter file | `\chapter` (or `\section` for article classes) per included file; create/rename/reorder/delete chapter edits `\include{…}`/`\input{…}` in the main file |
| Document bar | New chapter / Add figure | New chapter → `chapters/NN-slug.tex` with `\chapter{Title}\label{chap:slug}` + `\include`; Add figure → `figure` environment with `\includegraphics`, `\caption`, `\label{fig:…}` |
| Document Settings (04A) | form ⇄ `template.typ` config, parts, typography, logo | form ⇄ `settings.tex` (our templates) or standard preamble macros (`\title`, `\author`, `\date`) for foreign templates (§4); typography for Xe/LuaLaTeX via fontspec; citation style via biblatex `style=`; Compiler section (compiler, bibliography tool, shell escape) |
| Citations (08A) | numbering from compiled bibliography | cited keys + order from `.aux`/`.bcf`; numbering = first use; health checks unchanged (`refs.bib` sync is engine-neutral) |
| Research inserts | `@key`, `#quote[…] @key[p. 4]` | `\autocite[p.~5]{key}` etc. (D5); quote → `\enquote{…}~\autocite[p.~5]{key}` with csquotes, else plain TeX quotes (two backticks … two apostrophes) |
| Notes beside text / anchors | text-quote anchors | unchanged (engine-neutral) |
| Word counts / page budget | body words between matter labels | same rules on LaTeX prose (§2.3); page budget from the PDF + `tw-front-matter-end` / `tw-back-matter-start` positions |
| Spell check | Typst-aware tokenizer | LaTeX-aware tokenizer (§2.4) |
| ⌘K Manuscript search | `.typ` lines | `.tex` lines too |
| History (05A/05B) | source diff + rendered diff via diffmark | source diff unchanged; rendered diff via `latexdiff` (§7) |
| Export (06A/09A/09B) | PDF, PDF/A-2b, Supervisor review, source zip | same four: PDF, PDF/A-2b (`\DocumentMetadata`), Supervisor review (latexdiff), source zip ("Overleaf-ready") |
| GitHub backup | `.thesis/`, `exports/`, `library/pdf/` ignored | + LaTeX build products ignored (§3.3) |
| Settings | Editor › Compiler (Typst version) | + LaTeX pane: distribution, version, disk use, missing-package auto-install, "Use my own TeX installation" |
| Demo | LaTeX demo project read-only | the demo seminar paper "Sparse vs. Dense Retrieval: A Survey" is a full LaTeX project (biblatex, 3 chapters, figures, 12 pages) used by every LaTeX deep link |

---

## 2. Source understanding: `crates/latex-tools` + one engine-neutral facade

### 2.1 `crates/latex-tools` (new)
- [ ] A lossless, error-tolerant LaTeX tokenizer + light tree: control words/symbols, groups `{}`, optional args
      `[]`, comments `%`, math (`$…$`, `$$…$$`, `\(…\)`, `\[…\]`, math environments), environments
      `\begin{x}…\end{x}`, verbatim-like environments whose body is not parsed (`verbatim`, `lstlisting`,
      `minted`, `comment`, `Verbatim`; list in one place), `\verb|…|`, `\makeatletter` regions. Never fails:
      unbalanced input yields a tree with error nodes. Byte ranges map back to the text exactly.
- [ ] Same API shape as `typst-tools` so callers do not care about the language: `headings`, `count_words`,
      `scan_citations` (all cite commands of LaTeX, natbib and biblatex incl. starred and `[pre][post]` forms,
      comma-separated keys), `rename_citations`, `labels`, `references` (`\ref`, `\eqref`, `\autoref`,
      `\cref`/`\Cref`, `\pageref`), `includes` / `add_include` / `remove_include` / `rename_include` /
      `reorder_includes` (both `\include{chapters/x}` without extension and `\input{…}`), `rename_first_heading`,
      `plain_text`, `escape_text` (`& % $ # _ { } ~ ^ \`), `prose_runs` (for spelling), `main_file_candidates`
      (`\documentclass` + `\begin{document}`), magic comments (`% !TEX root = …`, `% !TEX program = …`).
- [ ] No GPL code: texlab's parser (GPL-3) and Overleaf's grammar (AGPL) are not used or copied.
- [ ] Tests: a corpus of real-world fixtures (ACL, IEEEtran, a memoir thesis, a KOMA thesis, an Overleaf
      export, broken input) with `insta` snapshots for headings, cites, labels, includes and word counts.

### 2.2 `crates/doc-tools` (new facade) and callers
Today `app` (outline, notes, library cites, frontmatter, write store/journal, diff, vcs labels/suggest),
`crates/vcs` (commit summaries) and `crates/spell` call `typst_tools` / `typst_syntax` directly.
- [ ] `doc-tools` owns `enum Lang { Typst, Latex }` (`Lang::of_path`: `.typ` / `.tex`, `.sty`/`.cls` count as
      LaTeX code, not prose) and the dispatching functions above. All callers switch to `doc_tools::…`; only
      `doc-tools`, `typst-engine`, `templates` (Typst config) and `typst-syntax-wasm` still import Typst crates.
- [ ] `typst-tools::summarize` / `diffmark` stay Typst-specific behind `doc-tools` (LaTeX rendered diff = §7).
- [ ] Hard-coded `.typ` checks (e.g. `library_cites.rs`, `notes.rs`, `projects.rs`, `library_index.rs`,
      `files.rs`, `diagnostics.rs`) go through `Lang`. A grep for `".typ"` outside `doc-tools`/tests/fixtures
      returns nothing new.

### 2.3 Word counting (LaTeX)
Count prose words in the body (between `tw-front-matter-end` and `tw-back-matter-start` when present, else
`\begin{document}`…`\end{document}`), including headings, captions and footnotes; excluding math, comments,
command names, arguments of non-text commands (`\label`, `\ref`, `\cite*`, `\includegraphics`, `\input`,
`\usepackage`, `\begin`, `\end`, lengths), verbatim and the bibliography. The rule table lives in
`latex-tools` and is tested against `texcount` results on the fixture corpus (±2 %).

### 2.4 Spell check (LaTeX)
- [ ] `spell` gets a LaTeX tokenizer via `doc-tools::prose_runs`: checks text and the text arguments of
      `\emph`, `\textbf`, `\textit`, `\section…`, `\chapter`, `\caption`, `\footnote`, `\item`, `\title`,
      `\enquote`; skips everything listed as non-text in §2.3. Hyphenation `\-` and `--`/`---` do not split
      words; `\"a`-style accents are decoded for checking.

---

## 3. Compiling: `crates/latex-host` + the TeX component

### 3.1 Distribution component (`tex:<year>`)
- [ ] Component `tex:2026` per target (`aarch64-apple-darwin`, `x86_64-apple-darwin`; Windows/Linux targets are
      added in Issues 8/9): a TinyTeX-based TeX Live 2026 with pdfLaTeX, XeLaTeX, LuaLaTeX, biber, BibTeX,
      makeindex, `latexdiff`, `kpsewhich`, `tlmgr`, and a preinstalled set of thesis packages (biblatex,
      csquotes, babel-english/german, hyperref, KOMA-Script, memoir, geometry, microtype, siunitx, booktabs,
      graphicx, xcolor, tikz/pgf, amsmath/amssymb, cleveref, glossaries, fontspec, lm, libertinus, newtx,
      zref, latexdiff, acl/IEEEtran templates' packages). Repacked, sha256 + minisign signed by our pipeline
      (`components/lib/pack-tex.sh`), never downloaded unsigned from third parties. Listed in the manifest with
      `size` and `installed_size`; replaces the reserved `texlive-basic` entry (overview §10).
- [ ] Missing packages install on demand: the log parser (§3.5) reports `File 'x.sty' not found`; `latex-host`
      maps the file to a TeX Live package with a file→package index shipped in the component
      (`tlpdb-files.json`, generated at pack time) and runs `tlmgr install <pkg>` against a pinned HTTPS CTAN
      mirror, then recompiles. Progress uses the existing `engine://package-progress` event. Offline → a clear
      diagnostic "Package siunitx is needed. Connect to the internet to install it." with Retry.
- [ ] Pinning: `thesis.toml [engine] version = "tex-2026"`. A project keeps its TeX Live year until the user
      changes it in Settings (same rule as the Typst pin). Frozen years install from TeX Live's historic archive.
- [ ] **Own TeX installation** (D1): Settings › LaTeX › "Use my own TeX installation" detects MacTeX/TeX Live
      (`/Library/TeX/texbin`, `/usr/local/texlive/*/bin/*`) and MiKTeX, shows version + path, and lets the user
      pick a folder. GUI apps do not inherit the shell `PATH`, so detection checks known locations explicitly.
      With an own installation, missing packages produce an instruction instead of auto-install (MiKTeX's own
      installer is allowed to run if the user enabled it there).
- [ ] Settings › LaTeX also shows disk use and "Remove LaTeX" (refused while a LaTeX project pins it).

### 3.2 `crates/latex-host` (new; no extra sidecar binary)
TeX already runs as separate processes, so crash isolation (overview §2.4) holds without a second engine binary.
- [ ] Same public surface as `engine-host`'s client as used by `app/src/services/write/engine.rs` (open, set
      file/update, compile, viewport/render pages, jump from click/cursor, page text, document info, fonts,
      export, restart, status events). The app's write service holds `enum Engine { Typst(EngineHost),
      Latex(LatexHost) }`; services above it do not branch on the engine except where the parity matrix says so.
- [ ] Builds run in `.thesis/build/` (`-output-directory`; subfolders of included files are pre-created, a known
      TeX limitation) so the project folder stays clean. Unsaved editor buffers are written to a shadow tree in
      `.thesis/build/src/` (TEXINPUTS points there first), so the preview shows unsaved text like Typst does.
- [ ] Pass orchestration in Rust (not latexmk, no Perl needed): draft pass → bibliography tool when citations or
      the `.bcf` changed (biber / BibTeX, detected from the preamble) → reruns while `.aux`/`.toc`/`.lof`/`.out`
      change or the log says "Rerun" (max 5) → makeindex / makeglossaries when their files exist.
      `-interaction=nonstopmode -file-line-error -synctex=1 -no-shell-escape` (unless D7 opt-in),
      `openout_any = p` so a document can never write outside the build folder.
- [ ] Cancellation: a newer edit kills the running pass (process group / job object, never orphaned TeX
      processes); the next one starts from the latest text (same coalescing rule as the Typst host).
- [ ] **→ 6b. Fast preview**: the preamble (everything before `\begin{document}`) is dumped into a format file once
      (`mylatexformat`, pdfLaTeX and XeLaTeX) and reused until the preamble changes; LuaLaTeX and any dump
      failure fall back to normal runs. While typing: one draft pass with the previous `.aux`; the full pass
      sequence runs after 2 s of idle and before export.
- [ ] Output: PDF → pages rendered with the existing `pdf` crate (PDFium) to PNG at the requested scale, served
      over `twpreview://` with a per-page content hash (hash of the page's content streams + resources), so only
      changed pages re-render and swap (overview §8 rule 8). The page text layer comes from `pdf::text`.
- [ ] SyncTeX: parse `.synctex.gz` in Rust (own parser in `latex-host`, MIT-compatible; or the MIT-licensed
      `synctex_parser.c` via `cc`) for click → source and cursor → boxes, mapping shadow-tree paths back to
      project paths.
- [ ] Document info: page count from the PDF; front/back matter and part pages from `zref` labels our templates
      write (`tw-front-matter-end`, `tw-back-matter-start`, `tw-part:KEY`, `tw-field:KEY` with positions via
      `zref-savepos`, read from the `.aux`). Foreign templates without labels: page budget counts all pages.
- [ ] Fonts list (Document Settings typography): fonts available to fontspec (component fonts + system fonts)
      for Xe/LuaLaTeX; a fixed list of LaTeX font packages for pdfLaTeX.
- [ ] Logs: every compile writes its TeX log to `.thesis/build/last.log`; Settings › LaTeX › "Show build log".

### 3.3 Project format (contracts; update overview §5.2 in the same PR)
```toml
[engine]
kind = "latex"
version = "tex-2026"            # pinned TeX Live year, or "system" for the user's own installation
main = "main.tex"

[engine.latex]                  # only for kind = "latex"
compiler = "lualatex"           # pdflatex | xelatex | lualatex
bibliography = "biber"          # biber | bibtex | none (detected, user-changeable)
shell_escape = false
```
- [ ] `EngineKind::Latex` stops being "reserved": remove the read-only gate (`core/src/project/fs.rs`,
      `services/projects.rs`, `services/write/mod.rs`) and every UI `readOnly` path that exists only for LaTeX
      (`shell/actions.ts`, editor setup, reader, paper note editor). Read-only stays for real reasons (conflict bar).
- [ ] Generated `.gitignore` for LaTeX projects also ignores `*.aux *.log *.out *.toc *.lof *.lot *.bbl *.blg
      *.bcf *.run.xml *.synctex.gz *.fdb_latexmk *.fls *.xdv` (in case the user also compiles elsewhere).
- [ ] History areas: `.tex`, `.sty`, `.cls`, `.bst` count as Writing (`crates/vcs/src/area.rs`).

### 3.4 Adopting existing LaTeX projects (folder, GitHub, Overleaf) **→ 6b**
- [ ] Detection: main file = `% !TEX root` target, else the single file with `\documentclass` + `\begin{document}`
      (several → the user picks in a small sheet); compiler = `% !TEX program`, else `fontspec`/`unicode-math`
      → LuaLaTeX, else pdfLaTeX; bibliography tool = biblatex `backend=` / presence of `\bibliography{}`;
      chapters = the main file's `\include`/`\input` order.
- [ ] Writes `thesis.toml` (kind `paper` or `masters-thesis` chosen by the user in the sheet), keeps every
      existing file untouched, adds the generated `.gitignore` entries only if no `.gitignore` exists.
- [ ] Overleaf zip: unpack into a new project folder (zip-slip safe, size limits). Overleaf git: clone via the
      existing git code with an Overleaf token (Keychain account `overleaf`); no push back to Overleaf.
- [ ] `refs.bib` handling: if the project already has `.bib` files, the library imports their entries (existing
      BibTeX import) and the app-managed `refs.bib` is only created if missing; foreign `.bib` files keep working
      (overview §6.2 foreign-entry rules).

### 3.5 Diagnostics from the TeX log
- [ ] A TeX log parser in `latex-host` (unit-tested on real logs): errors (`file:line: message` + context lines),
      warnings (undefined references/citations, missing characters in font, rerun hints), box warnings
      (Overfull/Underfull: hidden by default, shown as info when "Show layout warnings" is on).
- [ ] Humanized messages in `services/diagnostics.rs` for the 20 most common errors (Undefined control sequence,
      Missing $ inserted, Runaway argument, File not found, Missing \begin{document}, Environment undefined,
      Extra }, Misplaced alignment tab &, Citation undefined, Reference undefined, …), each with a test.
- [ ] TeX stops at fatal errors; then the preview keeps the last good PDF and shows "Showing last successful
      build" exactly like Typst (03E).

---

## 4. Document Settings for LaTeX (04A)
- [ ] Template manifest (`template.toml`) gets `engine = "latex"` support and, per field, a **target**:
      `target = { key = "supervisor" }` (a key in our `settings.tex`) or `target = { command = "title" }`
      (a standard preamble macro in the main file: `\title`, `\author`, `\date`, `\subtitle`). Typst templates
      keep their current schema (no target = Typst config key).
- [ ] Our LaTeX templates read every form value from `settings.tex`, one macro per field:
      `\twset{title}{When to Retrieve}`. `templates::latex_config` finds and replaces only the value group
      (brace-aware, comments and layout preserved, one undoable `doc://patched` edit), mirroring the Typst
      AST-precise edits. Form input is escaped with `latex-tools::escape_text`; a value that contains other
      macros shows as code with "Edit in source".
- [ ] Document Parts (before/after main text, toggles, order) for our LaTeX Thesis template via
      `\twset{parts-before}{abstract,toc,lof,lot}` / `parts-after`; foreign templates hide the section.
- [ ] Typography: body font (fontspec for Xe/LuaLaTeX; package list for pdfLaTeX), size via class option,
      citation style via biblatex `style=` (list = styles shipped in TeX Live: numeric, authoryear, apa, ieee,
      alphabetic, …). Logo: `\twset{logo}{figures/logo.pdf}`.
- [ ] Compiler section (new, owner-approved design): compiler, bibliography tool, TeX Live version, shell escape
      toggle with the D7 warning.
- [ ] Field ⇄ page mapping (click a title-page value → its form field and back) via the `tw-field:KEY` zref
      positions (§3.2); foreign templates map `\title`/`\author` via SyncTeX to the macro line.

## 5. Templates
- [ ] `templates/latex-thesis/` (our own; LuaLaTeX; `scrreprt`-based, EN/DE via babel, biblatex authoryear
      default, `settings.tex`, parts, title page with logo, declaration, appendix; MIT). Variants: bachelor,
      master, exposé (like Münster). Visual quality reviewed against the Münster Typst template.
- [ ] `templates/acl-paper/`, `templates/ieee-conference/`, `templates/latex-blank/`: scaffolds that rely on the
      TeX Live copies of `acl.sty` / `IEEEtran.cls`; fields `\title`/`\author` only. Licenses recorded in each
      `template.toml` (`credit`).
- [ ] Gallery (00D): LaTeX cards real, with preview thumbnails rendered by `latex-host`; filters by engine;
      **→ 6b:** "Import LaTeX template" accepts a folder or zip containing a `.cls`/`.sty` + example `main.tex`
      (`templates::import` grows a LaTeX path).
- [ ] Defaults: Typst stays default unless the user chose LaTeX in onboarding; then `latex-thesis` for thesis
      kinds and `latex-blank` for papers/reports.

## 6. Editor & UI
- [ ] CodeMirror LaTeX language: `@codemirror/legacy-modes` `stex` (MIT) as baseline highlighter; use a Lezer
      LaTeX grammar only if its license is compatible with the repo license (check `codemirror-lang-latex`:
      it is based on Overleaf's grammar, so verify before use). Syntax colours map to the existing tokens
      (§7.1 Syntax: commands = keyword `#B04A9B`, args/strings `#A35F00`, labels `#2E8A7A`, refs/cites accent,
      comments `#8A8A8E`, sectioning commands bold).
- [ ] Completion providers (seams in `features/write/seams.ts`): LaTeX commands + environments (static list
      from TeX Live docs, ~600 most common, with snippet placeholders), labels, cite keys (library provider with
      D5 insertion), file paths, packages (from the component index).
- [ ] `~/features/research/format.ts` (cite + quote text) branches on the project's language and bibliography
      package (D5). One function per language, tested.
- [ ] All "Coming soon" usages for LaTeX are removed (11C, 00C, 00D, project cards, toast "LaTeX projects open
      read-only", `latex_gallery()` stub, Overleaf entry); the `comingSoon` component prop stays for future use.
- [ ] Status bar: "Compiled with LuaLaTeX in 0.9 s" / "Compiling…" (spinner only after 400 ms) /
      "Installing siunitx…".

## 7. History & export
Issue 6: PDF + Source zip only; the rest of this section is **→ 6b**.
- [ ] Rendered diff (History) and **Supervisor review** export: `latexdiff --flatten --type=UNDERLINE` between
      the base version and now, compiled with the project's compiler in a scratch build dir. If latexdiff fails
      on exotic markup, fall back to `--math-markup=0` and then to a "changes not marked in this part" note.
- [ ] PDF/A-2b: our templates use `\DocumentMetadata{pdfstandard=a-2b}` (LaTeX kernel ≥ 2022) when the preset
      asks for it; foreign templates get it injected by the export wrapper; the result is validated with the
      existing PDF/A check (or veraPDF if already used). pdfLaTeX + LuaLaTeX supported; XeLaTeX shows
      "PDF/A needs pdfLaTeX or LuaLaTeX".
- [ ] `tw-mode` / `tw-link-color` export inputs reach LaTeX via a generated wrapper
      (`\def\twmode{final}\input{main}` with `-jobname=main`).
- [ ] Source zip ("Overleaf-ready"): main file, chapters, figures, `.bib`, `.cls/.sty`, `latexmkrc` with the
      compiler; no build products, no `.thesis/`, no `library/pdf/`.

## 8. Onboarding, demo, deep links
- [ ] 11C: LaTeX and Both become real choices; 11D installs the chosen components with real sizes; 11G lists
      them. Choosing LaTeX later from the New Project sheet installs the component inline (same progress UI).
- [ ] Demo seed: the seminar paper becomes a full LaTeX project (pdfLaTeX, biblatex/biber, 3 chapters, 2 figures,
      a table, 12 pages, cites into the demo library); `--scenario=compile-error-tex` adds an unsaved
      `\autocite{corrigan2024sirg}` typo for the LaTeX error card. `--demo` pre-installs the TeX component from
      the dev manifest (`components/build-dev.sh` gains `pack-tex.sh`; cached, not rebuilt every run).
- [ ] Deep links for every new/changed artboard (codes assigned when Paper designs are approved), at least:
      LaTeX write (03A-tex), LaTeX error (03E-tex), missing package installing, LaTeX Document Settings
      (04A-tex), Settings › LaTeX, Overleaf import sheet, adopt-folder sheet, onboarding 11C/11D with LaTeX.

## 9. Performance budgets (LaTeX; add to overview §9) **→ 6b**
Issue 6 keeps the keystroke budget (≤ 8 ms) and idle CPU 0 % (no TeX process alive when idle); the rest → 6b.
Reference: the demo LaTeX seminar paper (12 pp) and a 42-page LaTeX version of the demo thesis (fixture only).
| Metric | Budget |
|---|---|
| Keystroke → editor paint | ≤ 8 ms (same as Typst; compiles never touch the input path) |
| Pause → updated preview, 42 pp, fast preview on | p50 ≤ 1.2 s, p95 ≤ 2.5 s (M1 Pro) |
| Cold full build, 42 pp, packages installed | ≤ 8 s (UI shows the cached last PDF meanwhile) |
| Changed page swap after build | ≤ 1 frame after decode; unchanged pages not re-rendered |
| Idle CPU with a LaTeX project open | 0 % (no TeX process alive when idle) |
Measured in the PR with numbers; `bench.yml` gets a LaTeX compile bench.

## 10. Security
- [ ] Shell escape off by default (D7); `openout_any = p`; TeX runs with a minimal environment
      (`TEXMFHOME`, `TEXINPUTS`, `PATH` restricted to the distribution's bin dir).
- [ ] **→ 6b:** Overleaf zip import: zip-slip, symlinks and size limits checked; git clone uses the existing hardened path.
- [ ] Package installs only from the pinned HTTPS CTAN mirror; `tlmgr` signature verification stays on.

## 11. Design in Paper (gate 2, before UI code)
New or changed artboards (the design agent proposes codes): 11C/11D/11G with LaTeX, 00C with LaTeX selected,
00D with real LaTeX cards + Import, 03A with a LaTeX chapter (syntax colours, "Compiled with LuaLaTeX" status,
compiling state), 03E with a LaTeX error, missing-package installing state (inline, never modal), 04A for the
LaTeX Thesis template incl. the Compiler section, Settings › LaTeX pane, shell-escape warning. (Overleaf import
sheet and adopt-folder sheet **→ 6b**.) Everything else reuses existing artboards unchanged.

## Acceptance criteria
- [ ] Owner approved the plan (gate 1), the Paper designs (gate 2) and the result in the app (gate 3).
- [ ] Every parity-matrix row (minus the **→ 6b** parts) works on the demo LaTeX project and on a new LaTeX
      Thesis. (Real-world fixtures via adopt **→ 6b**.)
- [ ] A fresh macOS user account: onboarding with "LaTeX" → create a LaTeX Thesis → write with live preview →
      cite with `@` → a missing package installs itself → export PDF → milestone → GitHub backup.
- [ ] `--smoke` covers a LaTeX project (compile, edit, jump, export); `--scenario=compile-error-tex` passes.
- [ ] Keystroke ≤ 8 ms and idle CPU 0 % for LaTeX; Typst budgets unchanged (no regression). (Full §9 → 6b.)
- [ ] No "Coming soon" for LaTeX anywhere; no `LATER(issue-6)` markers left.
- [ ] Rust + UI checks from `CLAUDE.md` pass; CI green on `main` (§0).

## Non-goals
D8, plus: a TeX Live GUI package manager, BibTeX style (`.bst`) editing, LaTeX3 code intelligence, macro
expansion in the editor, PDF annotations from TeX, Windows/Linux packaging of the TeX component (Issues 8/9).
