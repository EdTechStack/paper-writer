# Issue 1: Foundation, Design System, Projects & Onboarding

> Read `00-overview.md` first. This issue builds the skeleton that every later issue extends: the workspace, the app shell, the full design system, storage, the component installer, a minimal Typst engine, templates, the projects home, and the complete first-run onboarding (including GitHub connect).
> When this issue is done, a fresh Mac can install the app, finish onboarding, download Typst, connect GitHub, create a thesis from the University of Münster template, see it on the projects home, and open it. The project workspace shows the sidebar and placeholder content areas that Issues 2–4 fill.

**Artboards in scope:** 00A Launch · 00B Projects · 00C New Thesis: Sheet · 00D Templates · 00E Project switcher · 10A Settings (shell + General + Account panes) · 11A–11G Onboarding · App Icon: Liquid Glass (as in-app asset; packaging in Issue 5) · ⌘K palette **shell** only (00F content is Issue 3).

---

## 1. Workspace & build setup

### 1.1 Tasks
- [ ] Create the monorepo layout exactly as in overview §4.2 (all crates may start nearly empty except the ones this issue implements).
- [ ] `rust-toolchain.toml` pinned to current stable. Edition 2024. Workspace-level `[workspace.dependencies]` for shared versions.
- [ ] Release profile: `lto = "fat"`, `codegen-units = 1`, `strip = true`, `opt-level = 3`, `panic = "unwind"` (app) / `"abort"` (engine, via its own profile override).
- [ ] Tauri 2 app in `crates/app` with `tauri.conf.json`:
  - `productName: "Paper Writer"`, identifier placeholder `io.github.edtechstack.paperwriter` (owner can change).
  - Main window: `width 1440, height 900, minWidth 1100, minHeight 720`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`, `trafficLightPosition: { x: 22, y: 26 }` (align native lights with the design's drawn ones: 18 px from the sidebar card's left edge, vertically centered in the 16 px titlebar row at top padding 14 + window inset 8), `visible: false` (shown after first paint to avoid a white flash), `transparent: false`, background `#FFFFFF`.
  - Force light appearance (v1 has no dark mode).
  - CSP: `default-src 'self'; img-src 'self' twpreview: twpdf: twthumb: data:; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src ipc: http://ipc.localhost`.
  - Capabilities: minimal; FS access only via our commands (no `fs` plugin exposed to UI).
- [ ] `ui/` with pnpm + Vite + SolidJS + TypeScript (strict). ESLint + Prettier. Path alias `~/`.
- [ ] `tauri-specta` export binary `export-bindings` writing `ui/src/ipc/bindings.ts`; CI check for staleness.
- [ ] GitHub Actions `ci.yml`: macOS runner: `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `pnpm typecheck`, `pnpm test`, bindings check, `cargo build --release -p app` + bundle size report (fail if DMG > 18 MB).
- [ ] `tracing` setup: stdout in dev, rolling file in `~/Library/Logs/Paper Writer/` in release; `RUST_LOG`-style filter in settings for debugging.
- [ ] `AppError` type in `crates/core` (see overview §6) and a `ui/src/ipc/client.ts` wrapper turning errors into typed results.

### 1.2 Demo mode (critical for every later issue)
- [ ] `paper-writer --demo [--fresh]` uses data dir `$TMPDIR/tw-demo/` and seeds the exact demo world from the designs via `fixtures/demo/seed.rs` (Rust, reusable by tests):
  - Profile: Lena Hoffmann · University of Münster · Computer Science · Master · English (the design shows TU Munich; see overview §1.4).
  - Projects (00B): **Master's Thesis** "When to Retrieve: Adaptive Retrieval for Grounded Language Generation" (Typst, chapter 3 of 6, 42 pages, due 14 Feb 2027); **Sparse vs. Dense Retrieval: A Survey** (Seminar paper, LaTeX: shows Coming soon); **Evaluating RAG under Distribution Shift** (Workshop paper, Typst, shared with 2); **Neural Ranking for Legal Document Search** (Bachelor's thesis, Jul 2024, Submitted). Archive has 2.
  - The Master's thesis project has the real Typst sources (chapters as in 03A, Table 3.1, etc.) so later issues compile real content.
  - Later issues extend the seed (papers, notes, history) in the same module.
- [ ] `--demo` also sets `onboarding_done = true` unless `--onboarding` is passed (to review 11A–11G).

---

## 2. Design system implementation (`ui/src/design`, `ui/src/components`)

### 2.1 Tasks
- [ ] `tokens.css`: every token in overview §7 (color, type, radius, shadows, materials, layout metrics) as CSS variables. **Pull values from Paper** with `get_computed_styles`/`get_jsx` (sidebar of 01A, toolbar of 01A, sheet of 00C, option cards of 11C, autocomplete popover of 03A, selection pill of 02A, page pill of 03A).
- [ ] `typography.css`: font-face for bundled woff2 (subset with `pyftsubset` in a build script `ui/scripts/subset-fonts.sh`; commit the outputs), utility classes `.t-eyebrow`, `.t-meta`, `.t-title-toolbar`, `.t-cite`, `.t-serif-quote`, …
- [ ] `motion.ts`: springs and helpers from overview §8 (`press()`, `enterPopover(anchorRect)`, `enterSheet()`, `slideStep(dir)`, `rubberband()`, `project()`), plus a `reducedMotion` signal that rewires everything to fades.
- [ ] Icons: export each distinct SVG from the Paper artboards into `icons/*.tsx` (sidebar icons, toolbar icons, chevrons, search, plus, gear, GitHub mark, laptop, download, check, clock, info, lock, upload, etc.). Keep stroke widths/paths exact.
- [ ] All components from overview §7.5, each with: a11y roles/labels, keyboard support, focus ring (`0 0 0 3px #2F6BEB40` outside, only on `:focus-visible`), pointer-down press feedback, disabled + "Coming soon" variant where applicable.
- [ ] A hidden dev route `#/gallery` rendering every component in every state (used for visual checks; excluded from production build via `import.meta.env.DEV`).

### 2.2 Component specifics worth getting exactly right
- **SegmentedControl** (00B "Recent | Due date | A–Z", 04A "Form | Typst", 11B "Bachelor | Master | PhD | Other"): track `#0000000B` radius 999 (toolbar variant: 30 px high) or radius 10 (form variant: 40 px high). Thumb white with `--sh-item`. Thumb position animates with `spring.default`. Arrow keys move the selection.
- **Toggle**: 38×22 track, on `#34C759`, off `#E5E5EA`, knob white with `0 1px 2px #0000002E, 0 0 0 .5px #0000000F`. Knob slides with `spring.snappy`. While pressed the knob stretches to 24 wide (Apple detail).
- **RadioCard** (11C, 11E): exact styles from 11C (selected: bg `#EAF0FD`, ring `0 0 0 1.5px #2F6BEB`, radio filled blue with 8 px white dot; unselected: white, ring `0 0 0 1px #E5E5EA`). Padding 16/18/20, radius 14, gap 14.
- **Sheet**: scrim `--c-scrim` over the *whole window including sidebar*. Sheet sits at top ≈ 15% of window height. Esc / Cancel closes. ⌘↩ confirms. Focus trap. Enter/exit per overview §8.
- **Glass Popover**: positioned with a tiny in-house anchor util (flip/shift within window, 8 px margin). `transform-origin` = anchor point.
- **Toast** (09B): white card radius 14, `--sh-sheet`-like shadow, 340 wide, icon (green check circle 28), title 13/590, meta 12 muted, actions as link buttons, "now" timestamp top-right.

---

## 3. App shell (`ui/src/shell`)

- [ ] **Window layout**: 8 px inset, sidebar card (244) + main area. Sidebar can collapse (toolbar icon in sidebar header, 16×16 "sidebar" glyph at top-right of the sidebar) with `spring.default` width animation, using a transform-based reveal (animate a clip/translate, then commit width) to avoid layout thrash.
- [ ] **Sidebar** modes:
  - *Home mode* (00B, 00D): search field "Search all projects ⌘K", PROJECTS (All Projects 7, Theses 3, Papers & Reports 4, Shared with me 1, Archive 2), ACROSS PROJECTS (All Papers 312, All Notes 97, Templates 5), footer avatar + name + settings gear.
  - *Project mode* (01A etc.): project header button (doc icon tile 30×30 with gradient `#FFFFFF→#EEF1F8`, title 13/600, subtitle 11 muted, up-down chevron) opening the **Project switcher** (00E). Then search "Search ⌘K", RESEARCH (Library, Reading, Notes), WRITING (Manuscript `.typ`, Title & Front Matter, Citations), PROJECT (History `vNN`, Export), then the contextual section (COLLECTIONS or OUTLINE, see overview §1.1), spacer, footer.
  - Selected item: white pill with `--sh-item`, icon turns accent, label weight 500. The pill **slides** between items with `spring.default` (one absolutely-positioned pill, not per-item backgrounds).
  - Counts are live from Rust state (events).
- [ ] **Toolbar** (52 px): NavArrows (back/forward through an in-app history stack; disabled arrow color `#C7C7CC`), title + subtitle, flexible space, contextual trailing controls (each feature provides its own).
- [ ] **Router**: a small typed router (no URL bar): `Route = { kind: "home", filter } | { kind: "templates" } | { kind: "project", projectId, view: "library"|"reading"|"notes"|"manuscript"|"frontmatter"|"citations"|"history"|"export", params } | { kind: "reader", projectId, citekey, mode } | { kind: "onboarding", step }`. Back/forward stack per window. ⌘[ and ⌘] navigate.
- [ ] **Keyboard map** (global; registered in Rust menu + UI handler): ⌘K palette · ⌘, settings · ⌘1…⌘8 = Library, Reading, Notes, Manuscript, Title & Front Matter, Citations, History, Export · ⌘⇧P All Projects · ⌘⇧N New Project · ⌘S Save version (Issue 4 wires the action; Issue 1 registers it and shows "Coming in a later step" toast in dev) · ⌘⇧E Export PDF · ⌘F contextual search.
- [ ] **Native menu bar** (Tauri menu): App (About, Settings…, Quit), File (New Project, Open…, Close Window), Edit (standard), View (Toggle Sidebar, Toggle Inspector), Go (the ⌘1–8 items), Window, Help. Menu actions dispatch the same UI actions as shortcuts.
- [ ] **⌘K palette shell**: glass sheet 680 wide (00F), input row with 18/22 font, "N results", `esc` kbd, grouped result list with section eyebrows, footer hints ("↑↓ navigate · ↩ open · ⌘↩ open in new tab · tab to filter"). In this issue it searches **Actions + Projects** only (fuzzy via a Rust `search_palette` command using `nucleo`). Issue 3 adds Papers/Highlights/Notes/Manuscript providers through a `PaletteProvider` trait.

---

## 4. Rust core, storage, settings

### 4.1 `crates/core`
- [ ] IDs (`ProjectId`, `NoteId`, … as ULIDs), `AppError`, `Paths` (app data, logs, cache, project root defaults `~/Thesis`).
- [ ] `project::Manifest` (thesis.toml schema from overview §5.2, serde, forward-compatible: unknown keys preserved via `#[serde(flatten)] extra: toml::Table`).
- [ ] `project::Project::create(params)`: creates folder (slugified title, dedupe `-2`), writes `thesis.toml`, `.gitignore`, materializes template files (see §6), writes `main.typ` + chapter files from template scaffold.
- [ ] `project::Project::open(path)`: validates, returns summary; LaTeX projects (`engine.kind = "latex"`) open read-only with banner state.
- [ ] `settings::Settings` (settings.toml) and `profile::Profile` (profile.toml) with typed defaults; atomic writes (write temp + fsync + rename).

### 4.2 `crates/store`
- [ ] SQLite with WAL, `PRAGMA foreign_keys=ON`, migrations embedded and applied at startup. Writer actor + read pool.
- [ ] `projects` table + registry operations: add/remove/list/archive/touch(last_opened)/set_status. List supports filters (Theses = kind in thesis kinds; Papers & Reports; Shared; Archive) and sorting (Recent, Due date, A–Z).
- [ ] `reindex_project(path)` skeleton (Issues 2–4 add their extractors). Startup: verify registry paths exist; missing projects show "Moved or deleted · Locate…" on their card.
- [ ] File watcher on the open project (debounced), emitting `fs://changed`.

### 4.3 Commands (this issue)
`app_bootstrap` (returns profile, settings, onboarding state, recent project, component status in one call so the first paint has everything), `projects_list`, `projects_create`, `projects_open`, `projects_archive`, `projects_set_status`, `projects_reveal_in_finder`, `projects_import_folder` (existing Typst folder → adds thesis.toml), `settings_get`/`settings_update`, `profile_get`/`profile_update`, `components_status`, `components_install` (Channel progress), `components_cancel`, `templates_list`, `templates_match_university`, `github_*` (see §8), `palette_search`.

---

## 5. Components installer (`crates/components`) & engine v0

### 5.1 Installer
- [ ] Implement overview §10 fully: manifest fetch (+ cached copy for offline), sha256 + minisign verification, resumable downloads (Range), parallel (max 3), atomic unpack (`tar.zst`), `installed.toml`, progress events with phases `queued | downloading(bytes,total) | verifying | installing | done | failed(reason)`.
- [ ] Requirements resolver: `ensure(["typst-engine@<pinned or latest>", "fonts-thesis", "styles-csl", "template:<id>"])` returns a plan with sizes (used by onboarding 11C/11D and by opening a project whose pinned engine is missing → inline banner "This project uses Typst 0.14.1 · Install (12 MB)").
- [ ] Dev manifest support (`TW_COMPONENTS_MANIFEST`), plus `components/build-dev.sh` that builds the engine locally and writes a dev manifest with correct hashes (signing skipped in dev via a debug-only flag).
- [ ] `release-components.yml` workflow: builds engine for `aarch64-apple-darwin` and `x86_64-apple-darwin` (and later Windows), packs fonts/styles/templates/dicts, generates and signs `components.json`, uploads to a GitHub Release.

### 5.2 Engine v0 (`crates/typst-engine`, `crates/engine-protocol`, `crates/engine-host`)
Only what onboarding and project creation need. Issue 2 completes it.
- [ ] `engine-protocol`: `PROTOCOL_VERSION = 1`; frames = u32 LE length + `postcard` payload; `Request`/`Response` enums with request ids; handshake `Hello { protocol, typst_version }`.
- [ ] Engine implements `World` with: project root, in-memory overlay of open files, fonts **only** from the components fonts dir (+ optionally system fonts, setting off by default for reproducibility), package cache in `components/packages` (download via `typst-kit` with allow-list), `sys.inputs` support.
- [ ] Requests in v0: `Open`, `SetFile`, `Compile` (returns diagnostics + page count + page hashes), `RenderThumbnail { page: 0, width_px }` (PNG), `ExportPdf { out, standard?: "pdf/a-2b" }`, `Shutdown`.
- [ ] `engine-host`: spawns the right version from `components/typst-engine/<ver>/`, handshake, timeouts, restarts on crash (max 3 per minute, then a sticky error state with "Restart compiler").
- [ ] Used in this issue for: project thumbnails (00B hero + cards) generated after creation/open and cached at `.thesis/thumb.png` + `twthumb://`; onboarding "verify install" step (compile a 1-line doc).

---

## 6. Templates

### 6.1 Template package format (contract used by Issues 2 & 5)
```
template/<id>/<version>/
├── template.toml        # metadata + config schema
├── lib.typ              # the template implementation: exports `thesis(...)` show-rule function
├── scaffold/            # files copied into a new project (main.typ, template.typ, chapters/*.typ, refs.bib, figures/)
├── assets/              # logos, etc.
└── preview.png          # gallery thumbnail (generated by CI from a sample compile)
```
`template.toml` (example = the Münster adapter, see §6.2):
```toml
id = "uni-ms-thesis"; version = "0.1.0+tw.1"; name = "Uni Münster"
engine = "typst"; min_typst = "0.13.1"
unofficial = true
credit = "Florian Bohlken · MIT · github.com/Flibbo/uni-ms-tt"
universities = ["University of Münster", "Universität Münster", "Uni Münster", "WWU Münster"]
[[variants]]                 # one gallery card per variant (00D)
id = "master";   name = "Uni Münster: Master's Thesis";   kinds = ["masters-thesis"];   badge = "Default"
[[variants]]
id = "bachelor"; name = "Uni Münster: Bachelor's Thesis"; kinds = ["bachelors-thesis"]; badge = "University"
[[variants]]
id = "expose";   name = "Uni Münster: Exposé";            kinds = ["expose"];            badge = "University"
[[fields]]   # drives Title & Front Matter form (Issue 2)
key = "title"; label = "Title"; type = "text"; multiline = true; icon = "title"
[[fields]]
key = "author"; label = "Author"; type = "text"; icon = "person"; from_profile = "name"
[[fields]]
key = "email"; label = "Email"; type = "email"; icon = "at"
[[fields]]
key = "matric"; label = "Student ID"; type = "text"; icon = "id"
[[fields]]
key = "degree"; label = "Degree"; type = "select"; icon = "cap"
options = ["Bachelor of Science", "Master of Science", "Bachelor of Arts", "Master of Arts", "Master of Education"]
[[fields]]
key = "supervisor"; label = "Supervisor"; type = "text"; icon = "people"; optional = true
[[fields]]
key = "first-assessor"; label = "First assessor"; type = "text"; icon = "people"
[[fields]]
key = "second-assessor"; label = "Second assessor"; type = "text"; icon = "people"
[[fields]]
key = "university"; label = "University"; type = "fixed"; value = "University of Münster"; icon = "building"
[[fields]]
key = "location"; label = "Location"; type = "text"; default = "Münster"; icon = "pin"
[[fields]]
key = "submission"; label = "Submission"; type = "date"; icon = "calendar"
[[fields]]
key = "logo"; label = "Logo"; type = "image"; default = "extras/logo.svg"; icon = "image"
[[front_matter]]   # toggles (04A); `movable = false` rows have no drag handle
key = "abstract"; label = "Abstract"; default = true; movable = false; options = { languages = ["en", "de"] }
[[front_matter]]
key = "toc"; label = "Table of contents"; default = true; movable = false; options = { depth = [1, 2, 3], default_depth = 2 }
# acknowledgements, list_of_figures, list_of_tables, declaration: movable = true
[typography]
body_font = ["New Computer Modern", "New Computer Modern Sans", "Libertinus Serif"]; body_size = [10, 11, 12]
citation_styles = ["ieee", "apa", "chicago-author-date"]
fonts_required = ["New Computer Modern", "New Computer Modern Sans", "FreeMono"]
[rules]
# no page limit known for Münster; the user can set one in thesis.toml
```
- [ ] Project-level `template.typ` (generated from scaffold) contains `#import "@tw/uni-ms-thesis:0.1.0": thesis` and a **single** `#let config = (variant: "master", …)` dictionary with all field values and front-matter toggles. `main.typ` does `#show: thesis.with(..config)`. This makes form ⇄ code editing an AST-precise edit of one dictionary literal (Issue 2).
  - *As implemented:* Typst package versions must be plain `major.minor.patch` (`0.1.0+tw.1` fails with "`0+tw` is not a valid patch version"), so the import uses the upstream version and the full component version `0.1.0+tw.1` is pinned in `thesis.toml` `[template]`; the engine host maps `@tw/<id>:<x.y.z>` to `components/templates/<id>/<pinned version>/` (`engine_host::open_for_project`). Config keys: see `templates/uni-ms-thesis/adapter/lib.typ` (`defaults`, `front-matter` dictionary) and `crates/templates/src/scaffold.rs`.
- [ ] Templates are resolved by the engine via a local package namespace `@tw/<id>:<version>` mapped to `components/templates/<id>/<version>/`.
- [ ] Review/export hooks: every template must honor `sys.inputs.tw-mode` ∈ {`final`, `review`} (review = line numbers via `par.line` numbering, wider margins, draft watermark off) and `sys.inputs.tw-link-color` (`black` for submission). Required by Issue 2 export presets. For third-party templates (like Münster) **our adapter** implements these hooks, never the upstream code.

### 6.2 First-party templates (sources in `templates/`, published as components)

#### University of Münster (unofficial), the default university template
Upstream: https://github.com/Flibbo/uni-ms-tt by Florian Bohlken, MIT license. Typst package `uni-ms-thesis` 0.1.0, written for Typst 0.13.1. It exports `expose`, `bachelor`, `master` (show-rule functions) and helpers `hline`, `location-date`, `code-header`, `cut-out`, `hexa-counter`. It depends on `@preview/outrageous:0.4.1`. It uses New Computer Modern (+ Sans) and FreeMono, A4 with 3 cm margins (4 cm bottom), 11 pt, justified, Roman page numbers for front matter and Arabic for the main part. Its title page has the centered university logo, a bold title, the degree statement in small caps, "Submitted by:", the author and student ID, and supervisor/assessors bottom-left with "Münster, <date>". It supports `lang: "de"` labels (Betreuer:in, Erstprüfer:in, …).

**Packaging: vendor + patch + adapter** (never edit upstream files in place, so updates stay easy):
```
templates/uni-ms-thesis/
├── UPSTREAM               # repo URL + pinned commit sha + upstream version 0.1.0
├── fetch-upstream.sh      # clones the pinned commit into upstream/ (CI and dev); verifies the commit sha
├── patches/               # minimal unified diffs applied on top of upstream (each also offered upstream as a PR)
│   ├── 0001-master-abstract.patch        # `master()` lacks the `abstract` parameter that `bachelor()` has
│   ├── 0002-location-date-param.patch    # title page uses datetime.today(); make location + date parameters
│   ├── 0003-outline-depth-param.patch    # outline depth is hard-coded to 2
│   └── 0004-spelling-assessor.patch      # accept `first-assessor`/`second-assessor` (keep old `assesor` names as aliases)
├── adapter/
│   ├── lib.typ            # exports `thesis(..config)`: picks variant, maps our config keys to upstream params,
│   │                      #   adds acknowledgements / list of figures / list of tables / declaration pages,
│   │                      #   applies body font override, citation style, tw-mode review/final, link color,
│   │                      #   places the <tw-front-matter-end> label before the main part
│   ├── declaration.typ    # "Declaration of academic integrity" page (EN/DE), adapted from upstream example/appendix
│   └── template.toml      # schema above
├── scaffold/              # main.typ, template.typ, chapters/01-introduction.typ … 06-conclusion.typ,
│                          #   abstract.typ, refs.bib, figures/ (taken from upstream example/, adapted)
└── LICENSE-upstream.md    # MIT text with Florian Bohlken's copyright (required by MIT)
```
- [ ] **Build** (`release-components.yml` + `components/build-dev.sh`): fetch upstream at the pinned commit, apply patches (fail the build if a patch doesn't apply), copy `adapter/` + `scaffold/` + licenses, **remove the logo SVG** from the package, pack as `template:uni-ms-thesis` component.
- [ ] **Logo:** the upstream repo contains the official university logo, but its usage rights are unclear (the upstream author's own TODO says to check the publication terms). So we **do not redistribute it**. The component manifest lists it as an `extra`. At install time the app downloads it **directly from the upstream GitHub repo at the pinned commit**, verifies the sha256, and stores it as `extras/logo.svg`. If that fails (offline, removed), the title page uses a neutral placeholder and the 04A Logo row shows "Replace" (the user can download the logo from the university's corporate design site).
- [ ] **Fonts:** add **New Computer Modern Sans** (GUST Font License) and **FreeMono** (GNU FreeFont, GPL with font exception) to the `fonts-thesis` component. The template needs them; Typst doesn't bundle them. Include their license files in the component.
- [ ] **Package dependency:** pre-fetch `@preview/outrageous:0.4.1` into the components package cache when the template installs, so the first compile works offline.
- [ ] **Compatibility:** upstream targets Typst 0.13.1; we ship the latest stable Typst. CI compiles the scaffold (all 3 variants, `lang` en and de, `tw-mode` final and review) with **every engine version we publish** and fails on errors. If a newer Typst breaks upstream, fix it with a patch in `patches/`, not by pinning old engines.
- [ ] **Unofficial label:** `unofficial = true` makes the UI show the "Unofficial" pill and the disclaimer (overview §1.4).
- [ ] **Updates:** a scheduled CI job (weekly) checks upstream for new commits/tags and opens a PR in our repo that bumps `UPSTREAM` and re-runs the patch + compile tests. Projects keep their pinned template version until the user chooses "Update template" in 04A.
- [ ] The 04A preview, onboarding chip and 00D thumbnails show the **real** Münster rendering. The Paper design's TU Munich title page is only a layout reference for the surrounding UI.

#### Plain Report
- [ ] **Plain Report** (Built-in; also embedded in the app binary as the offline fallback). Also used for kinds the Münster template doesn't cover (PhD dissertation, paper, seminar report).

#### LaTeX templates
- [ ] LaTeX templates in the gallery (ACL Paper 2-column, IEEE Conference) are **metadata-only entries** rendered with the Coming soon pattern (no LaTeX files shipped).

### 6.3 Templates gallery (00D)
- [ ] Grid of 3 columns: thumbnail card (`#F1F2F6` tile, page preview centered, radius 12), title 13/600, meta "Typst · Master's thesis" + pill (Default / University / Built-in / `acl.sty` / `IEEEtran` mono pill). Segmented "All | Theses | Papers". "Show in Finder" link. "Import template…" dashed card (accepts `.typ` file or folder → validates/creates `template.toml` with inferred fields; `.cls` → Coming soon message).
- [ ] Clicking a template opens the New Project sheet preselected with it.

---

## 7. Screens

### 7.1 00A Launch
- Centered stacked-sheets glyph (88×72 SVG from Paper, accent-tinted), Libertinus Serif italic 34/44 quote, Geist Mono attribution 11 px +0.12em. Bottom: 160×3 track with gradient fill (`#2F6BEB33 → #2F6BEB`) and "Paper Writer" 11 px.
- Only shown when startup work exceeds **400 ms** (e.g. first open of a big project). Otherwise go straight to the last project. Quote rotates from a small curated list of 12 writing quotes (public domain / attributed short quotes). The loader bar is **indeterminate** (sweeping gradient, 1.4 s loop, transform-only). Fade out with `fade.base` + slight scale 1.0→1.01.

### 7.2 00B Projects (home)
- Header "All Projects" + "3 theses · 4 papers & reports". Sort segmented. Primary "+ New Project".
- **CONTINUE WHERE YOU LEFT OFF** hero card (radius 16, hairline): left 360 px tinted panel (`linear-gradient(#EEF2FD, #E6ECFB)`) with the real first-page thumbnail; right: kind pill (accent-soft "Master's Thesis") + engine pill (grey "Typst"), title 22/28 700, chapter progress as 6 segmented bars (filled accent for done/current share), "Chapter 3 of 6", stats "42 pages", "14 Feb · due · 101 days", primary "Continue Writing" (opens Manuscript at last cursor).
- **ALL PROJECTS** grid (4 columns): thumbnail tile with page preview, status chip ("✓ Submitted" green on white), title 13/600, meta line + engine pill. Last tile = dashed "New Project" tile with "Thesis, paper or report · Or import from Overleaf / a folder" (Overleaf part is Coming soon). "Show all 7".
- Card hover: lift (translateY −2, shadow increases) with `spring.snappy`. Right-click context menu: Open, Reveal in Finder, Mark as Submitted, Archive, Remove from list.
- Empty state (no projects): a hero empty state with "Start your thesis" and the New Project button.

### 7.3 00C New Project sheet
- Header eyebrow "NEW PROJECT" + link "Import existing project…" (folder picker → `projects_import_folder`).
- "What's the working title?" + **BigTitleField** (30/36 600, accent underline 1.5 px, caret accent).
- Meta line under title, prefilled from profile: "Informatics · Due 14 Feb 2027 · English". Each segment is an inline editable token (click → small popover: field text input / date picker / language segmented).
- "What are you writing?" text-tab chooser: Master's Thesis · Bachelor's Thesis · PhD Dissertation · Paper · Seminar Paper / Report (selected = accent with leading dot). Hint line below updates ("40–100 pages · chapters"). When the profile university matches Münster, a sixth option **Exposé** appears after "Seminar Paper / Report" (the Münster template has an exposé variant; not in the design, same text-tab style).
- "Write in" (Set once for this project): Typst radio row (selected, "Recommended") + LaTeX row **disabled with Coming soon** (overview §7.6).
- "Template" row with select (matches university + kind; default from `templates_match_university`).
- Footer: "Saved to ~/Thesis · version history on from the first keystroke" (path is a link to change the location), Cancel, **Create** (⌘↩). Create → `projects_create` → open project at Manuscript. If the template/engine is not installed, Create shows inline progress in the button ("Installing template… 2 MB") and proceeds automatically.
- If GitHub is connected: after creation, a git repo is initialized and (if auto backup on) a private repo `<slug>` is created and pushed in background (§8.3).

### 7.4 00E Project switcher
Glass popover anchored under the sidebar project header (width 356): eyebrow "SWITCH PROJECT", rows (doc icon, title 13/600, meta 11 muted "Retrieval-Augmented LMs · Typst", ✓ on current), separator, "All Projects ⌘⇧P", "+ New Project… ⌘⇧N" (accent). Arrow-key navigation; type-to-filter.

### 7.5 10A Settings (shell)
- Modal panel 980×680 over the app with scrim (matches 10A): left nav (search "Search settings", PREFERENCES: General, Editor, Citations, Library & PDFs, Export; ACCOUNT: Sync & Backup, Account), right content with title 22/700, subtitle, section eyebrows, rows (title 13 + subtitle 12 muted, trailing control), close "×" circle top-right.
- This issue implements **General** (default project location, open last project on launch, show launch quote, language of UI (English only v1), "Reset onboarding") and **Account** (profile fields; GitHub account status with Switch/Sign out; components list with sizes, versions, Remove/Update; "Free up space"). Other panes render placeholder rows owned by later issues (`// LATER(issue-N)`).
- Settings search filters rows across panes (fuzzy on titles/subtitles) and highlights matches.

---

## 8. Onboarding (11A–11G + step 7 slot)

### 8.1 Mechanics
- [ ] Step registry: `steps: OnboardingStep[]`, each `{ id, component, canSkip, isVisible(state) }`. Progress dots count **visible** steps (Issue 3 inserts `import-library` as step 7; until then there are 7 dots). Dots: 6×6 `#D1D1D6`, active 18×6 accent, gap 8, bottom-centered 36 px from bottom.
- [ ] Layout per Paper: no sidebar; traffic lights at top-left (native); "‹ Back" link 14 px muted at (24, 66); centered stage with 40×40 app mark (from step 2 on; step 1 shows the 96 px icon), title 34/40, subtitle 15/22 muted, content, actions (primary 280×40 pill button + secondary text link 13 px muted).
- [ ] Transitions per overview §8 rule 5. Enter key = primary action. Esc does nothing (no accidental exit).
- [ ] State persisted after every step in `profile.toml`/`settings.toml` so quitting mid-way resumes at the same step.

### 8.2 Steps
1. **11A Welcome**: 96 px app icon (Liquid Glass rendition as layered SVG/PNG; see §9), "Welcome to Paper Writer", subtitle, 3 feature rows (34×34 tinted icon tile `#EAF0FD` radius 9 + title 13/600 + subtitle 12 muted): Library & highlights / Write with live preview / Every version saved. "Get started", "Takes about 2 minutes".
2. **11B About you**: Full name, University (with live match chip "✓ Münster template available" in green pill; tooltip carries the "Unofficial" disclaimer inside the field when `templates_match_university` hits; matching = case-insensitive aliases + fuzzy), Field of study, Degree segmented (Bachelor/Master/PhD/Other), Writing language segmented (English/German/Both). Inputs: filled `#F3F4F8`-like (use Paper value) radius 10, 40 high; focused = white with accent ring. "Continue", "I'll do this later" (skips; fields stay empty).
3. **11C How do you want to write?**: RadioCards: Typst (Recommended pill, "≈ 40 MB · installs in under a minute"), **LaTeX** and **Both** disabled with Coming soon. Sizes come from the manifest (real numbers; fall back to design copy if offline).
4. **11D Setting up Typst**: rows with status icons: Typst compiler `0.x.y` · Thesis fonts (Libertinus, New Computer Modern) with byte progress "18 of 28 MB" + 3 px bar · Citation styles (IEEE, APA, Chicago) · <University> template (only if matched). States: Waiting (grey ring), in progress (accent spinner arc), Done (green filled check, "Done" green text), Failed (red "Couldn't download · Retry"). "About 30 seconds left" (ETA from moving average throughput). **Continue is enabled immediately** ("You can keep going — we'll finish in the background"): downloads continue in background and later steps don't block. "Show details" expands a log list (component, URL host, size, sha prefix).
5. **11E Never lose a version**: RadioCards: "Back up to your own GitHub" (Free pill, 3 checklist bullets) / "Only on this Mac". Primary changes label: "Connect GitHub" (GitHub mark) vs "Continue". Helper "You'll sign in on github.com in your browser." "Decide later".
   - Connect → device flow (§8.3) → small sheet with user code (gap in design, see overview §1.3) → on success go to 11F.
6. **11F Connected to GitHub**: account card (avatar from GitHub with green check badge, name, "@login · signed in", "Switch account"), Repository name field with fixed prefix `github.com/<login>/` in muted mono and editable suffix (default slug from degree: `masters-thesis`; validate against GitHub naming rules + availability check debounced 300 ms via API → inline "Name already taken" red), "Who can see it" segmented Private (lock icon)/Public, toggles "Back up automatically · Every hour while you work" and "Save a version when you export a PDF", info line "We'll create github.com/… (private)". Primary "Create repository & continue" (creates the remote repo now via API; spinner in button), link "Use an existing repository…" (repo picker popover listing user's repos with type-to-filter).
7. *(slot for Issue 3: "Bring your papers")*
8. **11G You're all set, {first name}**: green check medallion (56 px, `#34C759` with 8 px soft halo), summary rows (Writing with: Typst ✓, Template: Münster thesis (unofficial) ✓, Backups: `github.com/…` mono ✓, Library: "N papers imported from Zotero" ✓ or "Empty — add papers anytime"). Rows still installing show a spinner instead of ✓ and resolve live. "3 THINGS TO TRY": ⌘K Search everything · @ Cite while you write · ⌘S Save a version (Kbd chips). Primary **Create my project** → opens 00C prefilled (title placeholder, kind from degree, template from match), with GitHub repo from 11F bound to it. Link "Open an existing project".

### 8.3 GitHub (`crates/github`) and minimal VCS bootstrap
- [ ] Device flow (**GitHub App**, see overview §3; no `repo` scope): `POST https://github.com/login/device/code` (client_id) → show `user_code`, open `verification_uri` in default browser, copy code to clipboard; poll `POST /login/oauth/access_token` respecting `interval` and `slow_down`; handle `expired_token`, `access_denied` (inline message on 11E). Cancel button in the code sheet.
- [ ] Store token in Keychain (`keyring`), fetch `/user` (login, name, avatar_url → cached avatar in app data). Sign out deletes token.
- [ ] `github_create_repo(name, private)` → `POST /user/repos` (`auto_init: false`, description "Thesis — created with Paper Writer", topic `paper-writer` via `PUT /repos/{o}/{r}/topics`).
- [ ] `github_check_name(name)` → `GET /repos/{login}/{name}` 404 = available.
- [ ] `crates/vcs` minimal: `init(project)` (git init, default branch `main`, `.gitignore`, initial commit "Create thesis" with trailer `Thesis-Version: 1`), `set_remote(url)`, `push(main + tags)` using token credential callback. Issue 4 builds everything else on this. Push runs in background. Status reported via `vcs://status`.

---

## 9. App icon (in-app usage)
- [ ] Export the icon artboard's main icon as layered assets: in-app usage needs a 96/40/30 px rendition (onboarding, welcome, about). Export via Paper `export` (PNG @2x/@3x) into `ui/public/brand/`.
- [ ] Generate `icon.icns` for the bundle now (from the 1024 px export) so the dock icon is correct during development. The macOS 26 Liquid Glass `.icon` (Icon Composer) with Dark/Clear/Tinted variants is done in Issue 5.

---

## 10. Acceptance criteria

- [ ] Fresh install (no app data) → onboarding 11A → 11G works end-to-end against the dev manifest (or real release) and GitHub (real account). Quitting at any step and relaunching resumes there.
- [ ] Typst engine + fonts + styles + Münster template (incl. logo extra and `outrageous` package) download with live progress. Corrupted download (tampered sha) is rejected with an inline Retry. Offline at 11D shows a clear inline error and lets the user continue.
- [ ] LaTeX is visible but disabled with the Coming soon pattern in 11C, 00C and 00D.
- [ ] Creating a project from the Münster template (each variant: master, bachelor, exposé) produces the folder layout in overview §5.2, compiles with the engine (0 errors) and shows a real thumbnail on 00B.
- [ ] Münster logo is fetched from upstream at install and verified. With the logo download blocked, the title page shows the placeholder and the Logo row offers "Replace". The "Unofficial" pill and disclaimer appear in 00C, 00D, 04A and on the 11B chip tooltip.
- [ ] If GitHub was connected, the new project is a git repo with an initial commit pushed to a new private repo.
- [ ] 00A, 00B, 00C, 00D, 00E, 10A (General/Account), 11A–11G screenshots from `--demo` match Paper (side-by-side images saved in `.context/screens/issue-1/`). Spacing within ±1 px on sampled measurements, exact colors/typography.
- [ ] Motion: sidebar selection pill slides; segmented thumbs slide; sheets/popovers enter from origin; onboarding slides forward/back symmetrically; reduced-motion falls back to fades (verified by toggling the system setting).
- [ ] Budgets: cold launch to first paint ≤ 350 ms and DMG ≤ 18 MB (report numbers).
- [ ] ⌘K opens the palette (Actions + Projects), ⌘, opens settings, ⌘1–8 navigate (placeholder views for unbuilt sections show an empty-state "Coming in a later step" in dev only).
- [ ] CI green, bindings up to date, `cargo test` includes: manifest round-trip, project create/open, component verify (good/bad sha, bad signature), engine handshake + compile fixture, device-flow state machine (mocked HTTP with `wiremock`).

## 11. Out of scope (later issues)
Editor & preview (2) · Front matter form (2) · Export (2) · Library/reader/notes/citations/⌘K content (3) · Onboarding step 7 (3) · History/diff/restore/scheduled backups (4) · signing/notarization/updater/Liquid Glass `.icon` (5).

## 12. Risks & notes for the agent
- `trafficLightPosition` must be re-applied after fullscreen toggle and window resize (known Tauri quirk). Listen to window events and reapply.
- WKWebView `backdrop-filter` needs `-webkit-backdrop-filter` too.
- SF Pro weights 510/590 work with `system-ui` in WebKit (variable font). Verify visually against Paper.
- Keep onboarding network-tolerant: every step must be completable offline except GitHub connect.
