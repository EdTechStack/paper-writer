# Issue 6b: agent brief

Lead branch: `windhoek/orchestrate-issue-06b` (workspace `windhoek`; Conductor may rename it, use `git branch --show-current` in the
lead worktree). Issue file: `docs/plan/06b-latex-import-review.md` (read `06-latex.md` §3.2–§3.4, §7, §9, §10 too).
Status: `docs/plan/06b-status.md`.

## Goal
Existing LaTeX work comes in and compiles without manual setup: a folder, a GitHub repo, an Overleaf zip or an
Overleaf git project goes through one small **Set up** sheet and becomes a normal LaTeX project. LaTeX gets the
rendered History diff, PDF/A and Supervisor review export, "Import LaTeX template", and a fast preview (dumped
preamble) that meets the §4 budgets. Typst does not change.

## Owner decisions (2026-12-06, gate 1)
- Adopt **in place**: the user's folder gets `thesis.toml`, `.thesis/` and version history; no file is changed,
  `.gitignore` only added when none exists. Same as Typst folder import today.
- Overleaf: **zip + git**. Git = URL + personal token (paid Overleaf), token in Keychain (service "Paper Writer",
  account `overleaf`), clone only, never pushes back to Overleaf.
- Projects that open read-only today (foreign LaTeX, no `[engine.latex]`) show the **Set up sheet** when opened;
  after it they are normal projects. No read-only editor for foreign LaTeX anymore.
- Fixtures: **open-licensed real projects** (IEEEtran sample = LPPL, KOMA/memoir sample docs from CTAN, an
  Overleaf-style thesis built from LPPL/CC/MIT parts). License noted in each fixture's `LICENSE`/`SOURCE.md`.
- History rendered diff for LaTeX: **built automatically, cached** per (base, target); quiet "Preparing marked
  pages…" state meanwhile; reopening is instant.
- Fast preview: format dump for **pdfLaTeX + XeLaTeX** only; LuaLaTeX keeps normal runs. Budgets measured on pdfLaTeX.

## Shared rules
- **Read order**: `CLAUDE.md`, `docs/plan/00-overview.md`, `docs/plan/06b-latex-import-review.md`, `06-latex.md`
  §3.2–§3.4/§7/§9/§10, this brief, your slice prompt.
- **Typst must not change.** Every Typst test, deep link and snapshot stays as it is.
- **Contract commit** (on the lead branch before wave 1; merge the lead first):
  - `crates/app/src/commands/adopt.rs` + `services/adopt.rs` (stubs): `AdoptDetection`, `AdoptParams`,
    `adopt_detect(path) -> Option<AdoptDetection>` (None = not a LaTeX folder that needs setup → caller falls back
    to `projects_import_folder`), `adopt_apply(params) -> ProjectSummary`.
  - `crates/app/src/commands/overleaf.rs` + `services/overleaf.rs` (stubs): `overleaf_import_zip(path) -> AdoptDetection`,
    `overleaf_clone(url, token, remember_token, on_progress: Channel<CloneProgress>) -> AdoptDetection`
    (`token: None` = use the saved one), `overleaf_token_saved() -> bool`, `overleaf_forget_token()`,
    `overleaf_discard(path)` (deletes only a folder this service created in this app run and nobody registered).
  - `RenderedDiffDto.unmarked: Vec<String>`: labels ("Appendix A") of parts whose changes could not be marked.
  - `ExportOverview.pdfa_blocked: Option<String>`: reason PDF/A is unavailable ("PDF/A needs pdfLaTeX or LuaLaTeX").
  - `latex_host::build::Runner.entry: Option<String>`: TeX source compiled instead of the main file, written to
    `<output_dir>/<stem>.entry.tex` and run with `-jobname=<stem>` (export wrapper, PDF/A injection).
- **One flow into the Set up sheet** (UI): folder import → `adopt_detect` → Some → sheet → `adopt_apply`; None →
  `projects_import_folder` as today. Overleaf zip/git → `AdoptDetection` → sheet; Cancel → `overleaf_discard`.
  Opening a registered `read_only` project (old foreign LaTeX, a GitHub clone of a LaTeX repo) → `adopt_detect(path)`
  → sheet. `ProjectSummary.read_only` keeps its name and now means "foreign LaTeX that still needs setup".
- **Detection** (owned by `adopt`, pure code in `crates/latex-tools/src/detect.rs`): main = `% !TEX root` target, else
  `latex_tools::main_file_candidates` (several → user picks; prefer `main.tex`/`thesis.tex` as default); compiler =
  `% !TEX program`, else `fontspec`/`unicode-math` → LuaLaTeX, else pdfLaTeX; bibliography = biblatex `backend=`
  (default biber) / `\bibliography{}` → BibTeX / none; chapters = the main file's `\include`/`\input` order; title
  from `\title{}` (plain text) else the folder name; kind guessed (`report`/`scrreprt`/`memoir`/`book` class →
  thesis kind, else paper), user changes it in the sheet.
- **Safety** (`06-latex.md` §10): zip import refuses absolute paths, `..`, symlinks; limits 2 GB unpacked, 20 000
  entries, 200 MB per file; unpacks into a staging dir then renames. Git clone uses the existing `vcs::clone` path
  (HTTPS only). latexdiff/TeX runs use the existing minimal-env `Runner`. Tokens never logged.
- **TeX**: dev/test TeX Live = `$TW_TEX_ROOT` (in env.sh; contains `latexdiff`, `mylatexformat`). Tests that need
  TeX skip with a printed reason when no TeX is found. latexdiff is Perl: call it with `/usr/bin/perl` + the script
  path from the distribution, PATH = dist bin + `/usr/bin:/bin`.
- **Demo data lives in the backend** (`fixtures/demo` = crate `tw-demo`); the UI never hard-codes demo content.
  New demo files per slice (to avoid conflicts): `adopt` → `fixtures/demo/foreign_latex.rs` (a registered foreign
  LaTeX folder "Seminar Thesis (Overleaf export)", read-only = needs setup, 2 `.tex` main candidates in a side
  scenario); `latexdiff` → `fixtures/demo/history_latex.rs` (the LaTeX seminar paper gets a history: 2 milestones
  `v1`, `v2` with real text changes in chapters 2–3 and one exotic-markup change for the "not marked" note).
  One call line each in `fixtures/demo/seed.rs`.
- **Store migrations**: none expected. If needed: `adopt` = `0011`, `overleaf` = `0012`.
- **IPC**: register every new command in `specta_builder()` (`crates/app/src/lib.rs`), `cargo bindings`, never hand-edit
  `ui/src/ipc/bindings.ts`. Commands stay thin; logic in services / domain crates.
- **No private `CARGO_TARGET_DIR`**: use the shared one from env.sh (disk is tight). Never copy it.
- **Commits**: commit after every working step with a plain message; only compiling states.
- **Checks before reporting**: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, tests of the
  crates you touched; UI slices also `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`.
- Later-issue work: `// LATER(issue-N): …` only (7/8/9). No other TODOs. No `LATER(issue-6b)` may remain.

## Design (Paper file "Thesis App", page "Consistency pass", new row below the Issue 6 row at y ≈ 11400)
One design agent, groups in this order. Duplicate the closest existing artboard; codes are proposals (check that a
code is unused first; suffix `-tex` like Issue 6).
### Group A: Bringing LaTeX in
1. **Set up sheet** ("Set up LaTeX project"), over Projects home: folder path line, Title, Kind (Paper / Report /
   Bachelor's / Master's thesis… = existing kinds), Main file (shown as text when one; a select when several),
   Compiler (pdfLaTeX / XeLaTeX / LuaLaTeX, with a small "Detected from `% !TEX program`" / "…from fontspec" /
   "Default for imported projects" hint), Bibliography tool (Biber / BibTeX / None), a summary line ("4 chapters ·
   refs.bib with 86 references will be added to your Library"), note "Your files stay as they are." Buttons Cancel /
   Set Up. Side frames: (a) several main files → Main file select open; (b) no main file found ("No file with
   \documentclass found in this folder.") with Set Up disabled.
2. **Overleaf import sheet** ("Import from Overleaf"): two ways in one sheet (segmented Zip / Git): Zip = drop zone +
   Choose File… + one-line how-to ("In Overleaf: Menu › Download › Source"); Git = Git URL field
   (`https://git.overleaf.com/…`), Token field, "Remember token in Keychain" checkbox, hint "Git access needs an
   Overleaf plan with Git integration." Side frames: cloning progress (same progress look as Open from GitHub),
   error (wrong token / not a LaTeX project). After success the Set up sheet follows (no own artboard).
3. **Projects home new-project tile**: "Import Overleaf / Folder" with Overleaf as a live link (no Coming soon). Small
   side frame or before/after crop is enough.
### Group B: History & export
4. **History rendered diff, LaTeX chapter**: the seminar paper's chapter in the rendered view with latexdiff marks
   (match the Typst rendered-diff look: insertions underlined in the accent/green used there, deletions struck in
   red), plus frames: "Preparing marked pages…" (quiet, keeps layout, no spinner before 400 ms) and the note
   "Changes in Appendix A aren't marked (unusual markup). See Source for them." (from `unmarked`).
5. **Export sheet, LaTeX**: formats PDF, PDF/A-2b, Source zip; the Supervisor review preset (marks changes since a
   milestone) available. Side frame: XeLaTeX project → PDF/A option disabled with "PDF/A needs pdfLaTeX or LuaLaTeX"
   and a "Change compiler…" link to Document Settings › Compiler.
6. **Templates — Import LaTeX template**: the 00D gallery after importing a LaTeX template (new card with engine badge),
   and the error text "This folder has no .cls or .sty file and no main.tex." Small side frames are enough.

**Approved 2026-12-06 (gate 2).** File "Thesis App" (`01M6KMWEXRH83MJCS6E719RBDK`), page **"Consistency pass"**, row at
y ≈ 12900. Node ids are the artboards; use their "Window" child for values; side frames beside each board hold states and
notes (follow them). PNGs: `windhoek/.context/06b/design/<code>.png` + `<code>-states.png` (copy them into your worktree's
`.context/` if you need them). Owner answers: zip drop/choose starts the import at once (Zip tab has no Import button);
XeLaTeX PDF/A: menu row disabled, "Change compiler…" sits in a hint line under the Format row; LaTeX diff marks appear in
place when ready (no swap, no opacity dip); Set up sheet offers all project kinds.
| Code | Title | Node | Slice |
|---|---|---|---|
| 00N-tex | Set up LaTeX project (+ several mains, no main) | 2L9E-0 | adopt-ui |
| 00P-tex | Import from Overleaf (zip, git, copying, errors) | 2LJB-0 | adopt-ui |
| 00B-tex | Projects — Import tile (Overleaf live) | 2M0R-0 | adopt-ui |
| 05A-tex | History — LaTeX rendered diff (+ preparing, unmarked note) | 2M9O-0 | export-history-ui |
| 06A-tex | Export sheet — LaTeX (+ format menu, XeLaTeX, Export view presets) | 2MJG-0 | export-history-ui |
| 00Q-tex | Templates — imported LaTeX template (+ error) | 2MXL-0 | export-history-ui |

## Slices
Worktrees `~/conductor/workspaces/thesis-app/06b-<slice>`, branches `06b/<slice>`. Every slice merges the lead branch
first (it has the contract commit).

### Wave 1 (backend, parallel with the design agent)
**adopt** — §1 detection + adopt + read-only replacement + `.bib` import + GitHub LaTeX repos.
- Owns: `crates/latex-tools/src/detect.rs` (new; export from `lib.rs`), `crates/app/src/{commands,services}/adopt.rs`
  (+ `services/adopt_tests.rs`), `crates/app/src/services/projects.rs` (import-folder LaTeX error removed; open of a
  read-only project still returns the summary, the UI shows the sheet), `crates/core/src/project/fs.rs` +
  `summary.rs` (read-only doc + gitignore-only-if-missing helper), `crates/app/src/services/sync/remote_projects.rs`
  (a cloned repo without `thesis.toml` but with a LaTeX main → keep the clone, register it as needs-setup: minimal
  manifest `kind = latex` without `[engine.latex]`; the 00J list also shows repos whose GitHub `language` is `TeX`),
  `fixtures/demo/foreign_latex.rs`.
- Behaviour: `adopt_detect` scans `.tex` files (skip `.thesis/`, `.git/`, build products; cap 2 000 files/50 MB);
  `adopt_apply` writes `thesis.toml` with `[engine] kind=latex version=<managed or system> main=…` +
  `[engine.latex]`, outline chapters from includes, title/kind from params; `.gitignore` only if none; `vcs::init`
  (works on an existing git repo: no history rewrite); imports every `.bib` entry into the library via the existing
  BibTeX import (`services/import.rs`), `refs.bib` only created if the project has no `.bib`; foreign `.bib` stays
  the source (overview §6.2). Already-registered project → update in place, same id.
- Acceptance: detection unit tests (magic root, single candidate, several, `% !TEX program`, fontspec → LuaLaTeX,
  biblatex backend=bibtex, `\bibliography` → BibTeX, include order, title with macros); adopt test on a temp copy of
  `fixtures/latex-tools/overleaf-export.tex` layout: files byte-identical afterwards (hash check), existing
  `.gitignore` untouched, opens editable and compiles (skip without TeX); re-adopting a registered read-only project
  keeps its id; GitHub clone of a LaTeX repo registers as needs-setup (local bare repo test).

**overleaf** — §1 Overleaf zip + git.
- Owns: `crates/app/src/{commands,services}/overleaf.rs` (+ tests), `crates/vcs/src/clone.rs` / credentials (add
  user+token basic credentials for non-GitHub HTTPS hosts; no GitHub behaviour change), token storage helper (own
  small module with an in-memory store for tests; `keyring` like `crates/github/src/token.rs`).
- Merges: `06b/adopt` once it has `detect` (for building the `AdoptDetection`); until then call
  `services::adopt::detect_folder` from the contract stub.
- Behaviour: zip → staging dir under `~/Thesis` (`projects_default`) → rename to `<title-slug>` (unique, like
  `target_dir`); a zip with one top folder is flattened. Git → URL must be `https://git.overleaf.com/<id>` (or
  `https://www.overleaf.com/project/<id>` → rewritten); clone with user `git` + token; then remove the remote (no
  push back possible); errors in plain words ("Overleaf refused the token.", "This project has no .tex file with
  \documentclass.").
- Acceptance: zip-slip / absolute path / symlink / size-limit / entry-limit tests each refused with a clear error and no
  files left; flattening test; URL rewrite tests; clone from a local `file://` bare repo in tests (token path unit
  tested with a fake credentials callback); token store set/get/forget; `overleaf_discard` refuses folders it did
  not create.

**latexdiff** — §3 rendered diff + Supervisor review marks + re-export from a version.
- Owns: `crates/latex-host/src/diff/**` (new: materialize base + target trees, `latexdiff --flatten
  --type=UNDERLINE` (fallback `--math-markup=0`, then per-included-file: diff the file alone, on failure use the
  target text unmarked and report its label in `unmarked`), compile with the project's compiler via `Runner`
  (scratch root under `.thesis/diff/<base>-<target>/`, full mode)), the LaTeX branches of
  `crates/app/src/services/diff/**` (rendered diff fills `RenderedDiffDto` incl. pages, changes from the latexdiff
  markers, `unmarked`, cache by (base, target), `export_review` for LaTeX, `reexport_version` for LaTeX = checkout the
  version into a scratch tree + full build), `crates/app/src/commands/diff.rs` (only if a DTO doc needs it),
  `fixtures/demo/history_latex.rs`.
- Acceptance: tests (skip without TeX): two versions of a 3-chapter doc → PDF with marks, `changes` non-empty and in
  document order; exotic markup case → fallback path + label in `unmarked`; cache hit second call (`cached = true`,
  < 50 ms); review export PDF has marks; re-export of `v1` produces a PDF; Typst diff tests unchanged.

**tex-export** — §3 PDF/A + export wrapper + export visibility (backend) + §2 Import LaTeX template.
- Owns: `crates/app/src/services/export.rs` + `export_tests.rs` (remove the LaTeX refusals, wrapper via
  `Runner.entry`: `\def\twmode{final}` + link colour + optional `\DocumentMetadata{pdfstandard=a-2b}` injection before
  `\input{main}` when the main file has no `\DocumentMetadata`; review path calls `diff::export_review`),
  `crates/latex-host/src/host.rs` export handling (`ExportPdf` uses `inputs` → entry), `crates/latex-host/src/export.rs`
  (new: entry builder), the latex templates' PDF/A preset (`templates/latex-*/**` only for `\DocumentMetadata`),
  `crates/templates/src/import.rs` LaTeX path (folder or zip with `.cls`/`.sty` + example `main.tex` → template
  component, `engine = "latex"`, preview rendered like other LaTeX templates), `ExportOverview.pdfa_blocked`.
- Merges: nothing but the lead (`Runner.entry` is in the contract). The review path calls `services::diff::export_review`;
  latexdiff fills it.
- Acceptance: PDF/A export of the demo seminar paper (pdfLaTeX) and a LuaLaTeX template passes the existing PDF/A
  check; XeLaTeX → `pdfa_blocked` set and export refused with that text; `tw-mode`/`tw-link-color` reach the document
  (test doc prints `\twmode`); page ranges work for LaTeX; template import tests (folder, zip, missing `.cls` error,
  zip-slip refused) and a scaffold-from-imported-template compile (skip without TeX).

**fastpreview** — §4 fast preview + budgets + bench.
- Owns: `crates/latex-host/src/build/**`, `crates/latex-host/src/shadow.rs`, `crates/latex-host/benches/**` (new),
  `fixtures/latex/bench-thesis/**` (new: 42-page LaTeX version of the demo thesis, pdfLaTeX + biblatex),
  `.github/workflows/bench.yml` (LaTeX compile bench, label `perf` / manual), `docs/plan/00-overview.md` §9 (add the
  LaTeX budget rows).
- Behaviour: preamble (text before `\begin{document}` of the main file incl. its hash) dumped with `mylatexformat`
  into `.thesis/build/fmt/<hash>.fmt` (pdfLaTeX `-ini -jobname … "&pdflatex" mylatexformat.ltx`, XeLaTeX same), draft
  passes use `-fmt` + `\endofdump`-aware main; dump in the background once, reused until the preamble hash changes;
  dump failure or LuaLaTeX → normal runs (remember failure per hash, no retry loop); full passes run normally. Never a
  TeX process alive when idle.
- Acceptance: tests (skip without TeX): format reused across edits in the body, rebuilt after a preamble edit, broken
  preamble falls back; numbers in the report for every §4 budget row (pdfLaTeX, 42 pp, this M1 Pro: pause → preview
  p50/p95 over 20 edits, cold full build, pages re-rendered per edit, idle `pgrep` = 0) with the bench command; Typst
  budgets unchanged.

### Wave 2 (after gate 2 + the wave-1 backend they need)
**adopt-ui** — Set up sheet, Overleaf sheet, Projects home, read-only → sheet.
- Owns: `ui/src/features/projects/**`, `ui/src/features/adopt/**` (new), `ui/src/features/sync/OpenFromGithub*`
  (LaTeX repo → sheet), LaTeX read-only paths in `ui/src/shell/actions.ts` + `features/write/ManuscriptView.tsx`
  (`read_only` now opens the sheet instead of a read-only editor).
- Merges: `06b/adopt`, `06b/overleaf`.
- Artboards: Group A. Deep links per approved codes (Set up sheet, several mains, no main, Overleaf zip, Overleaf git,
  cloning, error).
- Acceptance: vitest for the flows (folder → detect → sheet → apply; None → import_folder; Overleaf cancel → discard;
  read-only project open → sheet); no "Coming soon" for Overleaf; snapshots next to the artboards.

**export-history-ui** — Export sheet + History rendered diff + Templates import for LaTeX.
- Owns: `ui/src/features/{export,history,templates}/**`.
- Merges: `06b/latexdiff`, `06b/tex-export`.
- Artboards: Group B. Deep links per approved codes (rendered diff, preparing, unmarked note, export LaTeX, export
  XeLaTeX, template imported / error).
- Acceptance: vitest (formats per engine + `pdfa_blocked`, rendered toggle visible for LaTeX, preparing state, unmarked
  note); Typst 05A/06A deep links unchanged; snapshots next to the artboards.

**fixtures** — §1 real-world fixtures + parity run.
- Owns: `fixtures/latex/{overleaf-thesis,ieee-paper,koma-thesis}/**` (new; each with `SOURCE.md` + license),
  `crates/app/tests/latex_fixtures.rs` (or `crates/app/src/smoke_latex.rs` extension), `crates/app/src/smoke_latex.rs`.
- Merges: `06b/adopt`, `06b/tex-export`, `06b/latexdiff`.
- Acceptance: each fixture: adopt without manual edits → compile → outline/word count/cites/labels → SyncTeX jump →
  spell → export PDF + PDF/A (not for XeLaTeX) + source zip → milestone → rendered diff after an edit; failures fixed in
  the owning code are reported back (orchestrator routes them).

## Waves
- Wave 0 (orchestrator): plan commit, contract commit, env.sh.
- Wave 1: adopt, overleaf, latexdiff, tex-export, fastpreview (+ the design agent).
- Wave 2: adopt-ui, export-history-ui, fixtures.
- Review: orchestrator merges, `/code-review high`, full checks, every deep link snapshotted, owner gate 3.
