# Issue 6: agent brief

Lead branch: `berlin/orchestrate-issue-06` (workspace `berlin`; Conductor may rename it, use `git branch --show-current`
in the lead worktree). Issue file: `docs/plan/06-latex.md` (items marked **→ 6b** are out of scope, see
`06b-latex-import-review.md`). Status: `docs/plan/06-status.md`.

## Goal
LaTeX becomes a real second engine for projects the app creates: onboarding, New Project and Templates offer it;
a LaTeX project gets the same editor, live preview with click ↔ source, errors in plain words, outline,
Document Settings, `@` cite, word counts, spell check, history (source diff), export (PDF + source zip) and
GitHub backup. TeX Live is a downloadable component; missing packages install themselves. Typst does not change.

## Owner decisions (2026-12-05, gate 1)
- D1–D8 of `06-latex.md` approved as recommended (managed TinyTeX-based TeX Live + "Use my own TeX installation";
  pdfLaTeX for imports / LuaLaTeX for our templates; compile on pause; 4 LaTeX templates; `@` inserts
  `\autocite`/`\citep`/`\cite`; shell escape off by default; D8 out of scope).
- Split: Issue 6 + 6b (adopt/Overleaf, Import LaTeX template, latexdiff, PDF/A, fast-preview format, budgets).
- Until 6b: foreign LaTeX folders (no app-written `[engine.latex]`) open **read-only as today**; Export for LaTeX
  shows **PDF + Source zip only** (PDF/A and Supervisor review hidden, never "Coming soon"); History shows the source
  diff only (rendered toggle hidden for LaTeX).
- §0 CI diet + red-CI fix = own small slice in wave 1.

## Shared rules
- **Read order**: `CLAUDE.md`, `docs/plan/00-overview.md`, `docs/plan/06-latex.md`, this brief, your slice prompt.
- **Typst must not change.** Every Typst test, deep link and snapshot stays as it is.
- **One engine seam**: `crates/latex-host::LatexHost` exposes the same public methods as `engine_host::EngineHost`
  that the app uses (`new`, `events`, `compile`, `request`, `call`, `start`, `restart`, `shutdown`, `pid`,
  `overlay_text`, `is_sticky`, `version`) and speaks the **existing `engine_protocol` `Request`/`Response`** types
  in-process (no sidecar binary, no new protocol). Requests a LaTeX build cannot answer return
  `Response::Error`-style empty answers, never panics. The app holds `enum Engine { Typst(Arc<EngineHost>),
  Latex(Arc<LatexHost>) }` (`crates/app/src/services/write/engine_kind.rs`, created by `write-latex`) and nothing above the
  write service branches on the engine except where the parity matrix says so.
- **One language seam**: `crates/doc-tools` owns `enum Lang { Typst, Latex }` (`Lang::of_path`) and dispatches to
  `typst-tools` / `latex-tools` with the same function names (`headings`, `count_words`, `scan_citations`,
  `rename_citations`, `labels`, `references`, `includes`, `add_include`, `remove_include`, `rename_include`,
  `reorder_includes`, `rename_first_heading`, `plain_text`, `escape_text`, `prose_runs`). After this issue only
  `doc-tools`, `typst-engine`, `typst-tools`, `templates` (Typst config) and `typst-syntax-wasm` import Typst
  crates; `grep -rn '"\.typ"\|\.typ\b' crates/app/src` outside tests finds nothing new.
- **Project format** (contract commit, `crates/core/src/project/manifest.rs`): `[engine] kind = "latex"`,
  `version = "tex-2026" | "system"`, `main = "main.tex"`, `[engine.latex] compiler = "pdflatex"|"xelatex"|"lualatex"`,
  `bibliography = "biber"|"bibtex"|"none"`, `shell_escape = false`. A LaTeX project is **editable iff it has an
  `[engine.latex]` table** (app-made); without it it stays read-only (adopt = 6b).
- **TeX runs** with `-interaction=nonstopmode -file-line-error -synctex=1 -no-shell-escape` (unless the project
  opted in), `openout_any=p`, a minimal env (`TEXMFHOME`, `TEXINPUTS`, `PATH` = the distribution's bin dir +
  `/usr/bin` for Perl), output in `<project>/.thesis/build/`, unsaved buffers in `.thesis/build/src/` (shadow tree,
  first in `TEXINPUTS`). Never leave a TeX process alive when idle; a newer edit kills the running pass (process
  group). Pass orchestration in Rust (no latexmk).
- **Distribution location**: managed TeX lives in `<components>/tex/<year>/` (component id `tex`, version `2026`,
  replaces the reserved `texlive-basic`). Dev/test: `TW_TEX_ROOT` (absolute TeX Live root with `bin/<arch>/`)
  overrides discovery; the orchestrator provides one at `$TW_TEX_ROOT` in `env.sh`. Tests that need TeX skip with a
  printed reason when no TeX is found (never fail CI for a missing TeX).
- **IPC**: new commands only in `crates/app/src/commands/latex.rs` (contract commit, thin; services fill them).
  Settings › LaTeX: `latex_status`, `latex_use_system`, `latex_set_auto_install`, `latex_remove`,
  `latex_reveal_log`. Document Settings Compiler: `FrontMatterForm.latex: Option<LatexCompilerForm>` +
  `frontmatter_set_compiler`. Compile status text: `engine://compiled` carries `engine_label`
  ("LuaLaTeX", "Typst 0.15.1"). Package installs reuse `engine://package-progress` (`spec` = TeX package name).
  Regenerate bindings with `cargo bindings` after any DTO change; never hand-edit `ui/src/ipc/bindings.ts`.
- **Demo data lives in the backend** (`fixtures/demo` = crate `tw-demo`). The UI never hard-codes demo content.
  The seminar paper "Sparse vs. Dense Retrieval: A Survey" becomes a full app-made LaTeX project (pdfLaTeX,
  biblatex/biber, 3 chapters, 2 figures, a table, ~12 pages, cites into the demo library). `--scenario=compile-error-tex`
  adds an unsaved `\autocite{corrigan2024sirg}` typo.
- **Licenses**: no GPL/AGPL code copied or linked (texlab, Overleaf grammar, `codemirror-lang-latex` if it derives
  from Overleaf). TeX Live itself is a separate downloaded component (aggregation, fine). Record each template's
  license in its `template.toml` `credit`.
- **Store migrations**: none expected. If a slice needs one: `texlive` = `0010`, `write-latex` = `0011`.
- **Commits**: commit after every working step with a plain message; only compiling states. Merge the lead branch
  (and named producer branches) when your prompt says so.
- **Checks before reporting**: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, tests of
  the crates you touched, and for UI slices `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`.
- Later-issue work: `// LATER(issue-6b): …` only. No other TODOs.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, groups in this order. Duplicate the closest existing artboard; codes are proposals.
### Group A: Setup
1. **11C-tex Onboarding — Writing engine**: Typst / LaTeX / Both are all real choices (no Coming soon); LaTeX picked.
2. **11D-tex Onboarding — Installing**: LaTeX component row with real size (≈ 110 MB download) next to / instead of
   Typst; progress per row.
3. **11G-tex Onboarding — Ready**: lists the LaTeX component.
4. **00C-tex New Project — LaTeX**: engine radio on LaTeX; template list filtered to LaTeX templates (LaTeX Thesis
   default for thesis kinds); inline install progress when LaTeX is not installed yet (same progress UI as 11D,
   never modal).
5. **00D-tex Templates — LaTeX cards**: real LaTeX cards (LaTeX Thesis, ACL Paper, IEEE Conference, Blank LaTeX)
   with page previews and the engine badge; engine filter. No Import change (6b).
### Group B: Writing
6. **03A-tex Write — LaTeX chapter**: a LaTeX chapter of the demo seminar paper in the editor with LaTeX syntax
   colours (overview §7.1: commands `#B04A9B`, args `#A35F00`, labels `#2E8A7A`, refs/cites accent, comments
   `#8A8A8E`, sectioning bold), preview beside it; status "Compiled with pdfLaTeX in 0.9 s". Small side frame:
   "Compiling…" state (spinner only after 400 ms).
7. **03E-tex Write — LaTeX error**: the error card for "Undefined control sequence" humanized ("\autocitee is not a
   known command. Did you mean \autocite?") with quick fix; preview shows "Showing last successful build".
8. **03M Write — Installing a package**: status "Installing siunitx…" inline while the preview keeps the last
   build; second frame: offline diagnostic "Package siunitx is needed. Connect to the internet to install it." + Retry.
### Group C: Settings
9. **04A-tex Document Settings — LaTeX Thesis**: the form for our LaTeX Thesis template (title page fields, Document
   Parts, Typography with fontspec fonts and citation style) plus a new **Compiler** section (compiler, bibliography
   tool, TeX Live version, "Allow shell escape" toggle). Side frame: the shell-escape confirmation ("Lets this
   document run programs on your Mac. Only turn on for documents you trust.").
10. **10A-latex Settings — LaTeX**: new pane: distribution (Managed TeX Live 2026 / Use my own TeX installation with
    detected path + version, Choose folder…), disk use, "Install missing packages automatically" toggle,
    "Show build log", "Remove LaTeX" (disabled with a reason while a LaTeX project uses it).
**Approved 2026-12-05 (gate 2, owner checked in Paper).** File "Thesis App" (`01M6KMWEXRH83MJCS6E719RBDK`), page
**"Consistency pass"**, row at y = 11400. Node ids are the artboards; use their "Window" child for values. PNG references in
`berlin/.context/06/design/<code>.png` (11D-tex, 03M, 04A-tex PNGs predate the last fixes; Paper is the truth: 11D has no
"Citation styles" row + a "Both" side frame, 03M uses `algorithm2e`, 04A preview header says "University name").
| Code | Title | Node |
|---|---|---|
| 11C-tex | Onboarding — Writing engine | 2IJC-0 |
| 11D-tex | Onboarding — Installing (+ Both frame) | 2ILN-0 |
| 11G-tex | Onboarding — All set | 2IO6-0 |
| 00C-tex | New Project — LaTeX (+ template menu, install states) | 2IQA-0 |
| 00D-tex | Templates — LaTeX cards (+ engine filter menu) | 2IYV-0 |
| 03A-tex | Write — LaTeX chapter (+ compiling states) | 2J76-0 |
| 03E-tex | Write — LaTeX error (+ copy for 5 more errors) | 2JNO-0 |
| 03M | Write — Installing a package (+ offline, own TeX) | 2JYY-0 |
| 04A-tex | Document Settings — LaTeX Thesis (+ Compiler, shell-escape alert) | 2KAP-0 |
| 10A-latex | Settings — LaTeX (+ other pane states) | 2KTU-0 |

## Slices
Worktrees `~/conductor/workspaces/thesis-app/06-<slice>`, branches `06/<slice>`. Every slice: merge the lead branch
first (it has the contract commit).

### Wave 1 (backend, parallel with the design agent)
**ci** — §0.1 + §0.2 of the issue file.
- Owns: `.github/workflows/**`, the git test helpers of `crates/vcs` and `crates/app/src/services/{vcs,sync}` tests
  only (initial branch `main` set explicitly).
- Acceptance: the 10 failing `vcs`/sync tests pass with a system git whose `init.defaultBranch` is `master`
  (`GIT_CONFIG_GLOBAL` pointing to a temp file in the test run proves it); workflow YAML valid
  (`actionlint` if available); docs-only change skips CI; summary of expected macOS minutes per PR in the report.

**latex-tools** — §2.1, §2.3 of the issue file + language intelligence.
- Owns: `crates/latex-tools/**` (contract commit created the API with empty bodies), `fixtures/latex-tools/**`.
- Also: `ide` module used by `LatexHost` for `Autocomplete`/`Tooltip`/`Definition`: completion of commands +
  environments (static list ~600 with snippet placeholders, in a data file), `\ref{`/`\eqref{` labels, cite keys
  (given the bib keys), file paths in `\input`/`\include`/`\includegraphics`, packages in `\usepackage` (given a
  package list); definition `\ref`→`\label`, `\input`→file, macro→`\newcommand`; tooltip for cite/ref.
- Acceptance: lossless tokenizer (concat of tokens == input, property test), never panics on broken input
  (fuzz-style test over the corpus with random truncation), `insta` snapshots for headings/cites/labels/includes/
  word counts on ≥ 6 fixtures (ACL, IEEEtran, memoir thesis, KOMA thesis, Overleaf-style export, broken input),
  word counts within ±2 % of `texcount` (run `texcount` from `$TW_TEX_ROOT` to produce the expected numbers once;
  commit them), include edits round-trip.

**doc-tools** — §2.2 + §2.4.
- Owns: `crates/doc-tools/**` (new), `crates/spell/**`, and the import/dispatch lines of every current
  `typst_tools`/`typst_syntax` caller in `crates/app/src/**` and `crates/vcs/**` (switch to `doc_tools::…`; do not
  change behaviour for `.typ`). Hard-coded `.typ` checks in `library_cites.rs`, `notes.rs`, `projects.rs`,
  `library_index.rs`, `files.rs`, `diagnostics.rs`, `write/outline.rs`, `commands/outline.rs` go through `Lang`.
- Merge nothing but the lead; `latex-tools` returns empty results until it lands (fine for wiring).
- Acceptance: all existing tests pass unchanged; new tests per facade function for both languages (LaTeX ones may be
  `#[ignore]`d until `latex-tools` merges, the orchestrator un-ignores at merge); spell LaTeX tokenizer tests (§2.4
  incl. `\-`, `--`, `\"a`); grep rule from Shared rules holds.

**texlive** — §3.1 + Settings › LaTeX backend.
- Owns: `components/lib/pack-tex.sh` (new), `components/build-dev.sh` (tex step, cached by input hash, not rebuilt
  every run), `components/lib/make-manifest.py`, `crates/components/**` (manifest id `tex`), `crates/latex-host/src/dist/**`
  (find distribution: `TW_TEX_ROOT` → managed `<components>/tex/<year>` → system: `/Library/TeX/texbin`,
  `/usr/local/texlive/*/bin/*`, MiKTeX; tool paths; `tlmgr install` against a pinned HTTPS CTAN mirror; file→package
  index `tlpdb-files.json` generated at pack time), `crates/app/src/services/latex.rs` (Settings › LaTeX status,
  own installation, auto-install toggle in `tw_core::settings`, remove refused while pinned), the onboarding /
  New Project component plan entries for LaTeX (`services/onboarding*` or wherever the Typst engine component is
  planned — find it; add `tex` with real `size`/`installed_size`).
- Component content per issue §3.1 (TinyTeX-based TeX Live 2026, pdfLaTeX/XeLaTeX/LuaLaTeX, biber, BibTeX,
  makeindex, latexdiff, kpsewhich, tlmgr + the thesis package list); packed with sha256; dev manifest unsigned like
  the others.
- Acceptance: `components/build-dev.sh` produces `tex-2026-<host>.tar.zst` + manifest entry; installing it via the
  components manager into a temp dir yields a working `pdflatex --version`; `tlmgr install` of one small missing
  package works into that copy (network test, `#[ignore]` by default, run once and report); system TeX detection
  unit-tested with fake trees; `latex_status` returns real values.

**latex-build** — §3.2 build part + §3.5 log parser.
- Owns: `crates/latex-host/src/{lib.rs host impl, build/**, log/**, shadow.rs}` (the contract commit made the
  module files; `view/**`, `dist/**`, `ide_bridge.rs` are other slices'), `crates/app/src/services/diagnostics.rs`
  (LaTeX humanizer: the 20 common errors of §3.5, each tested; "Did you mean" via close command names from
  `latex-tools`).
- Behaviour: `LatexHost` keeps overlays (Update/SetFile like `EngineHost`'s mirror), writes the shadow tree,
  pre-creates include subfolders in the build dir, runs draft pass → bibliography tool when cites or `.bcf`
  changed → reruns while `.aux/.toc/.lof/.out` change or the log says Rerun (max 5) → makeindex/makeglossaries
  when their inputs exist; full sequence after 2 s idle and before export, single draft pass while typing.
  Cancellation kills the process group. `Compile` returns `CompileResult` with diagnostics from the log (file,
  line, message, severity; box warnings as info only when "Show layout warnings" is on). Missing `.sty`/`.cls` →
  ask `dist` for the package → install (when allowed) with `engine://package-progress` → recompile; offline →
  the diagnostic from the issue. Writes `.thesis/build/last.log`. Fatal error → keep last good PDF.
- Acceptance: log parser unit tests on ≥ 10 real logs (commit them under `crates/latex-host/tests/logs/`),
  integration tests (skip without TeX) compiling a 3-chapter biblatex doc with pdfLaTeX and LuaLaTeX, rerun
  logic, cancellation leaves no TeX process (`pgrep` check), unsaved overlay text appears in the PDF text.

### Wave 2 (backend; start as wave-1 slots free up)
**latex-view** — §3.2 output part + SyncTeX + doc info + ide bridge.
- Owns: `crates/latex-host/src/{view/**, synctex/**, ide_bridge.rs}`.
- Merges: `06/latex-build`.
- Behaviour: PDF pages → PNG at the requested scale via `crates/pdf` (PDFium) with a per-page content hash (content
  streams + resources) so unchanged pages are never re-rendered; `RenderPages`, `Viewport`, `RenderThumbnail`,
  `PageText` (from `pdf::text`), `JumpFromClick`/`JumpFromCursor` via an own Rust `.synctex.gz` parser (shadow paths
  mapped back to project paths), `DocumentInfo` (page count; outline from `latex-tools::headings` per included
  file; labels; cited keys + first-use order from `.aux`/`.bcf`; word count; front/back matter + part pages and
  `tw-field:KEY` positions from `zref` labels in the `.aux`), `ListFonts` (fontspec-visible fonts for Xe/LuaLaTeX,
  fixed package list for pdfLaTeX), `Autocomplete`/`Tooltip`/`Definition` via `latex-tools::ide`.
- Acceptance: SyncTeX parser tests on committed `.synctex.gz` fixtures (click → line within ±1, cursor → box on the
  right page); page hash stable across rebuilds when the page did not change and different when it did;
  DocumentInfo test on the demo seminar paper.

**templates-tex** — §4 + §5 (no Import).
- Owns: `templates/latex-thesis/**`, `templates/acl-paper/**`, `templates/ieee-conference/**`,
  `templates/latex-blank/**`, `crates/templates/**` (manifest `engine = "latex"`, field `target`, `latex_config`
  brace-aware `\twset{key}{value}` patching + `\title`/`\author`/`\date` macros, scaffold for LaTeX writing
  `[engine.latex]`, gallery entries real with previews rendered by `LatexHost` instead of `latex_gallery()`
  Coming-soon stubs, defaults per kind), `components/lib/pack-template-*.sh` for LaTeX templates if they ship as
  components, `crates/app/src/services/frontmatter.rs` LaTeX branch (fills `FrontMatterForm` incl. Document Parts
  and Typography for LaTeX; field ⇄ page mapping data via `tw-field:KEY`).
- Merges: `06/doc-tools` (frontmatter.rs imports change there).
- Template content per issue §5: LaTeX Thesis = LuaLaTeX, `scrreprt`, EN/DE via babel, biblatex authoryear,
  `settings.tex`, parts, title page with logo, declaration, appendix, variants bachelor/master/exposé, writes the
  `tw-front-matter-end` / `tw-back-matter-start` / `tw-part:KEY` / `tw-field:KEY` zref labels; MIT.
- Acceptance: scaffold → compile (skip without TeX) for every template and variant; `latex_config` round-trip
  tests (comments/layout preserved, escaping via `latex-tools::escape_text`, macro values read as code);
  gallery test (no LaTeX entry has `coming_soon`).

**write-latex** — app integration (§3.3, outline/doc bar, export, status, Compiler section).
- Owns: `crates/app/src/services/write/**` (engine selection via `Engine`, LaTeX gate, outline + New chapter /
  Add figure for LaTeX), `crates/app/src/services/{export.rs, thumbnails.rs, projects.rs, latex_project.rs,
  diff/mod.rs (LaTeX: source diff only)}`, `crates/core/src/project/{fs.rs, summary.rs}`, `crates/store/src/registry.rs`
  (read-only only for foreign LaTeX), `crates/vcs/src/area.rs` (`.tex .sty .cls .bst` = Writing), generated
  `.gitignore` for LaTeX (§3.3), `crates/app/src/smoke*.rs` LaTeX path.
- Merges: `06/doc-tools`, `06/latex-build` (and `06/latex-view` when it lands).
- Export: PDF (full pass sequence, `tw-mode`/`tw-link-color` via a generated wrapper `\def\twmode{final}\input{main}`
  with `-jobname=main`) and Source zip ("Overleaf-ready": main, chapters, figures, `.bib`, `.cls/.sty`, `latexmkrc`
  with the compiler; no build products, `.thesis/`, `library/pdf/`). `frontmatter_set_compiler` writes
  `[engine.latex]` and restarts the host. `engine_label` filled.
- Acceptance: existing write/export/diff tests unchanged; new tests: open app-made LaTeX project → edit → compile
  (skip without TeX) → New chapter adds `chapters/NN-slug.tex` + `\include`; rename/reorder/delete edit the main
  file; foreign LaTeX folder stays read-only; source zip content list; `--smoke` LaTeX run (compile, edit, jump,
  export).

**seed** — demo + scenario + deep-link setup.
- Owns: `fixtures/demo/**`, scenario code for `compile-error-tex`, `--demo` preinstalling `tex` from the dev manifest.
- Merges: `06/templates-tex`, `06/write-latex` before final verification.
- Acceptance: `scripts/dev.sh --demo` opens the seminar paper as an editable LaTeX project that compiles (~12 pages,
  bibliography resolved); `--scenario=compile-error-tex` shows the error; seed unit tests updated.

### Wave 3 (UI; after gate 2 and after wave 2 merged into the lead)
**editor-ui** — §6 editor + Write screens.
- Owns: `ui/src/features/write/**`, `ui/src/features/preview/**`, `ui/src/features/research/format.ts` (+ tests),
  the LaTeX-only `readOnly` paths in `ui/src/shell/actions.ts`, `ui/src/features/reader/ReaderView.tsx` (read-only
  prop only).
- Build: `@codemirror/legacy-modes` `stex` highlighter mapped to the token colours (Lezer grammar only if its
  license is verified compatible; say what you checked), folding, bracket matching, `\begin{x}` auto-closes
  `\end{x}`, ⌘/ toggles `%`, completion via the existing `engine_complete` seam, `@` cite picker inserting per D5
  (prose only; Esc keeps a literal `@`), status bar texts ("Compiled with LuaLaTeX in 0.9 s", "Compiling…" after
  400 ms, "Installing siunitx…"), LaTeX error card + offline Retry.
- Artboards: 03A-tex, 03E-tex, 03M. Deep links: `03A-tex`, `03E-tex`, `03M`, `03M-offline`.
- Acceptance: vitest for D5 insertion per bibliography package, `@` context rules, ⌘/, auto-close; snapshots of the
  deep links next to the artboards.

**setup-ui** — onboarding, New Project, Templates, project surfaces.
- Owns: `ui/src/features/{onboarding,projects,templates,launch,palette}/**`.
- Build: 11C/11D/11G with LaTeX/Both real, 00C with LaTeX enabled + filtered templates + inline install, 00D real
  LaTeX cards + engine filter, project cards/switcher/⌘K with the LaTeX badge (no "read-only" meta for app-made
  LaTeX), remove every LaTeX "Coming soon" and the "LaTeX projects open read-only" toast (keep the `comingSoon`
  prop).
- Artboards: 11C-tex, 11D-tex, 11G-tex, 00C-tex, 00D-tex. Deep links with the same codes.
- Acceptance: `grep -rn "Coming soon" ui/src` finds no LaTeX use; vitest for engine filter + default template per
  kind; snapshots next to the artboards.

**settings-ui** — Settings › LaTeX, Document Settings for LaTeX, export/history visibility.
- Owns: `ui/src/features/{settings,frontmatter,export,history}/**`.
- Build: 10A-latex pane, 04A-tex (form fields with "Edit in source" for macro values, Document Parts, Typography,
  Compiler section + shell-escape confirm), Export sheet for LaTeX shows PDF + Source zip only, History hides the
  rendered toggle for LaTeX.
- Artboards: 04A-tex, 10A-latex. Deep links: `04A-tex`, `04A-tex-shell-escape`, `10A-latex`.
- Acceptance: vitest per new pane/section; snapshots next to the artboards; Typst 04A/10A deep links unchanged.

## Waves
- Wave 0 (orchestrator): plan commit, contract commit (stubs compile, bindings regenerated), shared `TW_TEX_ROOT`.
- Wave 1: ci, latex-tools, doc-tools, texlive, latex-build (+ the design agent).
- Wave 2: latex-view, templates-tex, write-latex, seed (as slots free; ≤ 5 workers at once).
- Wave 3: editor-ui, setup-ui, settings-ui.
- Review: orchestrator merges, `/code-review high`, full checks, every deep link snapshotted, owner gate 3.
