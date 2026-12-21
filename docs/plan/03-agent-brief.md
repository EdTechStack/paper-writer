# Issue 3: shared brief for all slice agents

You are one of several agents implementing **Issue 3 (Research: Library, Reader, Notes, Citations & Search)** of
Paper Writer in parallel. The lead committed the **contracts** on the lead branch (commits "Issue 3 contracts…").
This file is committed so it survives a lost workspace; the live progress of every slice is in
`docs/plan/03-status.md`.

**Lead branch:** `bangkok/worktree-not-accessible` (Conductor may rename it; the current name is always the
first line of the "Lead log" in `docs/plan/03-status.md` on `origin`, or find it with
`git ls-remote --heads origin 'bangkok/*'`).

## Read, in this order
1. `CLAUDE.md` (repo root): commands, layout, UI plumbing.
2. `docs/plan/00-overview.md`: §5 formats, §6 IPC (**§6.2 = the Issue 3 contracts**), §7 tokens, §8 motion, §9 budgets.
3. `docs/plan/03-research-library-reader-notes-citations.md` (THE issue; your slice section below says which parts
   are yours) and `docs/plan/02b-writing-refinements.md` §C (how 2b changed Issue 3: no tabs, Notes window, grouped `@`).
4. The contracts (`git log --oneline origin/main..<lead branch>`; `git show --stat` of the contract commits):
   - Formats/settings: `crates/core/src/project/manifest.rs` (`Manifest.collections`, `CollectionDef`,
     `CollectionSpecial::Queue`), `crates/core/src/settings.rs` (`CitationSettings`, `LibrarySettings`,
     `MetadataSources`, `OnboardingState.library_import` / `StagedLibraryImport`).
   - Index: `crates/store/migrations/0002_library.sql` (library), `0003_notes.sql` (notes), `0004_search.sql`
     (search) + empty modules `crates/store/src/{library,notes,search}.rs` (each slice fills its own).
   - Crates: `crates/pdf` (`PdfEngine` API, `model.rs` IPC types, `detect.rs`), `crates/library` (`model.rs` =
     paper TOML schema, `view.rs` = Library/Reading/Highlights/Citations DTOs, `health.rs`, `citekey.rs`, `bib.rs`,
     `service.rs` `LibraryService`, `import/types.rs` = import DTOs), `crates/notes` (`model.rs` note file,
     `view.rs` DTOs), `crates/search` (`PaletteSection::{Papers,Highlights,Notes,Manuscript}`, `PaletteExtra`,
     `PaletteResults.scope`; new actions `library.add-paper`, `note.new`, `library.import-zotero`).
   - IPC (stubs that return empty data or `AppError` "Not available yet"): `crates/app/src/commands/{library,
     citations,reader,import,notes}.rs`, `commands/palette.rs` (`palette_search(query, project_id, scope)`),
     `commands/write.rs` `doc_replace_text` (**implemented**), services stubs `crates/app/src/services/{library,
     reader,import,notes,search}.rs` with one `…State` struct each in `AppState` (`state.library`, `.import`,
     `.notes`, `.reader`, `.search`). Events in `crates/app/src/events.rs` (`LibraryChanged`,
     `ImportProgressEvent`, `ResearchEvent`) and `commands/notes.rs` (`NotesChanged`, `NotesWindowEvent`), emitted
     via `state.notifier().research_event(…)`. `twpdf://` is registered (`schemes::twpdf` →
     `services::reader::serve_pdf_uri`); CSP allows `twpdf:`; capability `notes-*` exists.
   - Menu (`crates/app/src/menu.rs`): `library.add-paper` ⇧⌘A, `note.new` ⌥⌘N, `library.import-zotero`,
     `cite.insert` ⇧⌘C (Edit menu). Existing: `go.library` ⌘1 … `go.citations` ⌘6, `search.contextual` ⌘F
     (= Find in PDF / Search library / Search notes in those views), `search.palette` ⌘K.
   - UI: generated `ui/src/ipc/bindings.ts`; shared `ui/src/features/research/` (`cite`, `quote`,
     `insertAtLastCursor`, `citeTarget`, `undoInsert`, `citeText`, `quoteText`, `normalizeQuote`). Existing seams
     you plug into: `registerView` routes (`project:library|reading|notes|citations`, `reader`, home filters
     `all-papers` / `all-notes`), `registerRightPane("notes" | "paper", …)`, `registerCompletionProvider` (grouped
     API from 2b), `setProjectNav({ counts, collections })` + `projectNavHandlers.onCollection`,
     `registerPaletteSection`, `registerSettingsPane("citations" | "library", …)`, onboarding `insertStep(…, {
     before: "all-set" })` + `OnboardingData.library`, `setAddReferenceHandler` (diagnostics quick fix),
     `registerScreen`, `registerAction`.

**Contract rules.** Keep signatures/DTO shapes. If you must change a contract, make the smallest additive change,
regenerate bindings (`cargo bindings`), note it in your status section and in your final report. Never hand-edit
`bindings.ts`. Two slices touching the same command/DTO → the backend owner decides; UI slices ask via the
status file.

## Decisions already made (don't re-litigate)
- 2b wins over the original Issue 3 text: no tabs anywhere; the Notes pop-out is a **window** (`notes-<projectId>`,
  `#notes-window=<projectId>`, same lifecycle as the preview window); ⌘↩ in ⌘K = "open in the editor".
- Library `@` provider: priority 10, group **"From your Library"** above 2b's "References"; library papers and
  refs.bib entries merged by key (a key in both shows once, in the Library group). Candidates from
  `cite_candidates`; fuzzy matching in the UI.
- `refs.bib` holds **all** papers of the project (managed part sorted by key) + foreign entries kept verbatim
  below the marker (`library::bib::{HEADER, MARKER}`).
- Pages are 0-based everywhere in data/IPC; the UI prints `page + 1`. PDF geometry: points, top-left origin.
- `twpdf://<project-id>/<sha>/<page>/<scale>/<tx>_<ty>.png`, `…/<page>/low.png`, `twthumb://paper/<project-id>/<sha>`.
- Onboarding step 7 runs before any project exists: `import_run(project_id: None, …)` stages the import in
  `settings.onboarding.library_import`; the `import` slice runs it into the first project created (hook in
  `services::projects::create`) and the UI sets `OnboardingData.library` for 11G.
- Cite / Quote everywhere go through `~/features/research` (`doc_replace_text` → `doc://patched`); never edit
  editor state directly from another feature.
- Citations "IN YOUR BIBLIOGRAPHY" needs italic runs: `library` slice may extend the engine's
  `FormattedReference` (protocol v4 bump in `crates/engine-protocol` + `crates/typst-engine/src/compat/refs.rs`
  + manifest `protocol`), republishing the engine like the 2b engine slice did; otherwise derive the runs from
  the CSL output. Decide early, write it in the status file.
- PDFium: prebuilt `bblanchon/pdfium-binaries` (pinned version + sha256) fetched by `scripts/fetch-pdfium.sh`
  into `vendor/pdfium/` (gitignored), bundled into `Contents/Frameworks` (Tauri `bundle.macOS.frameworks`);
  `TW_PDFIUM_LIB` overrides. Until the `pdf` slice lands, reader calls return "not available yet".
- Settings panes Citations / Library & PDFs replace the Issue 1 placeholders (`settings/panes/Placeholders.tsx`).
- Copy: University of Münster, never TU Munich (overview §1.4). "Document Settings", never "Title & Front Matter".

## Paper (design spec)
File `01M6KMWEXRH83MJCS6E719RBDK`, page `p-7-0` "Full Design". Approved artboards (ids): 01A Library `I3K-0` ·
01B Dropping PDFs `MOH-0` · 01C Add Paper sheet `MOI-0` · 01D Reading queue `MOJ-0` · 01E Library search `QBX-0` ·
02A Reader `IF2-0` · 02B Highlights `IJ4-0` · 03A Write `IN6-0` · 03B Notes beside the text `IXE-0` ·
03D Notes window `M1Q-0` · 07A Notes `JRC-0` · 07B Notes search `QBY-0` · 08A Citations `JXT-0` ·
00F ⌘K palette `MOK-0` · 10A Settings `MOM-0` · 11C Onboarding option cards `QWL-0` · 11G All set `QWQ-0` ·
00B Projects (home sidebar) `HUR-0`.
**Gated (new, awaiting owner approval; find them by name with `get_basic_info`):** 11P Onboarding — Bring your
papers · 00G All Papers · 00H All Notes · 01F Library — Import from Zotero · 01G Library — Grid view ·
01H Library — Empty · 03H Write — Paper pane · 03I Write — Cite from your Library · 08B Citations — Edit Entry
sheet. Build gated screens **only after** the lead marks them approved in `docs/plan/03-status.md` (Lead log);
until then build everything else and the data/plumbing they need.
Load the guide first (`get_guide("paper-mcp-instructions")`). Pull exact values with `get_jsx`
(`includeNodeIds: false`) / `get_computed_styles`; never eyeball. Screenshot the artboard's **"Window"** child to
compare. Don't edit Paper; if the design is missing something, follow existing patterns and list it in your report.

## Environment (shared machine)
Run this in every fresh shell before cargo/scripts:
```bash
source ~/.cargo/env
export CARGO_TARGET_DIR=$HOME/conductor/workspaces/thesis-app/porto/target   # shared build cache; NEVER create another target dir
export TW_COMPONENTS_MANIFEST=file://$HOME/conductor/workspaces/thesis-app/bratislava/components/dist/dev-manifest.json
export TW_ENGINE_BIN=$HOME/conductor/workspaces/thesis-app/bratislava/.context/engine/tw-typst-engine
export TW_DEV_PORT=<your port>  TW_DEMO_DIR=/tmp/tw-demo-3-<your slice>
```
- The engine above is protocol v3 (= current `PROTOCOL_VERSION`). If those bratislava paths are gone, build your
  own: `components/build-dev.sh` (needs `python3.13`), then point `TW_COMPONENTS_MANIFEST` at
  `<your worktree>/components/dist/dev-manifest.json` and `TW_ENGINE_BIN` at the built `tw-typst-engine`.
- Shared cargo target: builds serialize on a lock ("Blocking waiting for file lock" is normal). Build only what you
  need (`cargo build -p app`, `cargo test -p <crate>`). Never `cargo clean`. Pitfall: cargo may reuse another
  worktree's artifact of a workspace crate (stale `tw-core` → bogus "missing field"): `touch` that crate's sources.
- `pnpm -C ui install` once in your worktree.
- `scripts/fetch-pdfium.sh` once in your worktree (since the `pdf` slice merged, `cargo build -p app` fails with
  "Library not found: ../../vendor/pdfium/lib/libpdfium.dylib" without it).
- Snapshots: `SNAP_DIR=.context/screens/issue-3 scripts/snap.sh <codes…>`. Use `--fresh` demo dirs when the seed or
  a migration changed (`scripts/dev.sh --demo --fresh …`; the `000N_*.sql` files may still change until Issue 3
  ships). Keep your Vite on your own port; never kill other agents' processes (app windows, vite, engines).

## Robustness (the owner switches Claude accounts; sessions stop abruptly, worktrees can disappear)
- **Commit after every meaningful step and push:** `git push -u origin issue-3/<slice>`. Only commit states that
  compile/typecheck (use a `WIP:` prefix freely).
- Keep your section in `docs/plan/03-status.md` current (on your branch, committed with your work): a 3–8 line log
  at the top of the section — done, in progress, next, blockers, contract changes. A fresh agent on another account
  must be able to resume from `origin/issue-3/<slice>` + that section alone.
- Resuming in a new worktree: `git fetch origin && git checkout -B issue-3/<slice> origin/issue-3/<slice>`, read
  your status section, continue.

## Git workflow
- First: `git fetch origin && git checkout -B issue-3/<slice> origin/<lead branch>` (or resume as above).
- Merge the lead branch again before finishing (`git merge origin/<lead branch>`). Merge a producer slice
  (`git merge origin/issue-3/<producer>`) when you depend on its work (see "Depends on"); re-run its tests.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Only touch files your slice owns, plus minimal **additive** edits to shared registries (`crates/app/src/lib.rs`
  lists, `commands/mod.rs`, `services/mod.rs`, `Cargo.toml` deps, `ui/package.json`, `ui/src/design/icons/**`
  additions, one-line hooks such as the watcher callback or `services::projects::create`) and overview sections you own.
- Do **not** open PRs or merge into the lead branch; the lead merges.

## Definition of done for a slice
- Your part of the issue implemented with tests; acceptance criteria you own (issue §12) checked with evidence.
- `cargo fmt --all`, `cargo clippy -p <your crates> --all-targets -- -D warnings`, tests of crates you touched; UI:
  `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint` (0 errors). Bindings fresh.
- Screens you own: deep links registered (codes below), snapshots in `.context/screens/issue-3/` compared with Paper,
  remaining differences listed.
- No TODOs; later-issue work gets `// LATER(issue-N): …`. Remove every `LATER(issue-3)` marker you resolve.
- Final report (your last message, ≤ 40 lines): done / not done, contract changes, test & perf numbers, screenshot
  paths, branch name + last pushed commit sha.

## Who owns what
| Slice (branch `issue-3/…`) | Owns (exclusive) | Depends on | Deep links | Port |
|---|---|---|---|---|
| `pdf` | `crates/pdf/**`, `crates/app/src/{commands,services}/reader.rs`, `schemes.rs` twpdf/twthumb-paper parts, `scripts/fetch-pdfium.sh`, `vendor/` setup, Tauri bundle frameworks config | (none) | (none) | 1451 |
| `library` | `crates/library/**` except `src/import/**`, `crates/store/src/library.rs` + `0002_library.sql`, `crates/typst-tools` (`scan_citations`, AST-aware key rename), `crates/app/src/{commands,services}/{library,citations}.rs` (+ `services/library*.rs`), engine `FormatReferences` runs (if chosen), §1, §3/§4/§7 backend | `pdf` (full text, thumbnails; merge mid-flight) | (none) | 1452 |
| `import` | `crates/library/src/import/**` (+ resolvers, zotero), `crates/app/src/{commands,services}/import.rs`, `fixtures/zotero/**`, `fixtures/http/**` (recorded responses) | `library`, `pdf` | (none) | 1453 |
| `notes` | `crates/notes/**`, `crates/store/src/notes.rs` + `0003_notes.sql`, `crates/app/src/{commands,services}/notes.rs` (+ Notes window, `window.rs` additions) | `library` (paper refs; merge mid-flight) | (none) | 1454 |
| `search` | `crates/search/**`, `crates/store/src/search.rs` + `0004_search.sql`, `crates/app/src/{commands/palette.rs,services/search.rs}`, `ui/src/features/palette/**` (00F rows for the new sections) | `library`, `notes` | 00F | 1455 |
| `seed` | `fixtures/demo/**` (§11 demo data: 128 papers, 1,412 highlights, 4 collections 34/21/52/17, 46 notes, reading states 01D, citation statuses 08A incl. `@dagnino2023fewshots` Ch 3 l. 58) | contract formats only | (none) | 1456 |
| `library-ui` | `ui/src/features/library/**` (01A, 01B, 01C, 01E + gated 01F, 01G, 01H, 00G), sidebar COLLECTIONS wiring (`projectNav`), drop handling | `library`, `import`, `seed` | 01A, 01B, 01C, 01E, 01F, 01G, 01H, 00G | 1461 |
| `reader-ui` | `ui/src/features/reader/**`, `ui/src/features/reading/**` (02A, 02B, 01D) + Paper right pane (gated 03H) | `pdf`, `library`, `seed` | 01D, 02A, 02B, 03H | 1462 |
| `notes-ui` | `ui/src/features/notes/**` (07A, 07B, 03B pane, 03D window boot in `ui/src/main.tsx` notes part only, gated 00H), CM6 live-preview markdown | `notes`, `seed` | 07A, 07B, 03B, 03D, 00H | 1463 |
| `cite-ui` | `ui/src/features/citations/**` (08A, gated 08B), `ui/src/features/write/intel/**` library `@` provider (gated 03I) + `@key` hover + "Add to refs.bib…" quick fix, `ui/src/features/research/**`, settings panes Citations + Library & PDFs (`ui/src/features/settings/panes/{Citations,Library}.tsx`, Placeholders cleanup), onboarding step 7 (`ui/src/features/onboarding/steps/BringYourPapers*`, gated 11P) | `library`, `import`, `seed` | 08A, 08B, 03I, 11P, 10A-citations, 10A-library | 1464 |

Watcher (`fs://changed`): each backend slice adds its own one-line hook where `FsChanged` is emitted
(`library/papers`, `refs.bib` → `library`; `notes/` → `notes`; `.typ` → `search` + `library` cite scan).
