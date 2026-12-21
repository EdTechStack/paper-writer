# Issue 7: agent brief

Lead branch: `shanghai/orchestrate-issue-07` (workspace `shanghai`; Conductor may rename it, use
`git branch --show-current` in the lead worktree). Issue file: `docs/plan/07-release-open-source.md`.
Status: `docs/plan/07-status.md`.

## Goal
The first public release, prepared completely inside the repo: the app is renamed to **Paper Writer**, the repo
contains no third-party paper content, one tag builds a signed-for-update macOS release, the repo has every
community file, docs and a GitHub Pages site, and the app has an updater, an About window, Acknowledgements and a
real Help menu. The outward steps (keys, new public repo, settings, rc.1) are a checklist the owner runs afterwards
with an agent; this run does **not** create repos, flip visibility, push tags or change GitHub settings.

## Owner decisions (2026-12-09, gate 1)
- **Name: Paper Writer** (owner chose it after the name check; accepted search noise). Bundle id
  **`io.github.edtechstack.paperwriter`**. Binary `paper-writer`.
- **R1 license: `MIT OR Apache-2.0`** (dual). Fonts keep OFL, templates their own licenses.
- **R2/repo: new public repo `EdTechStack/paper-writer` with a fresh history** (one clean initial commit of the final
  tree). No transfer. `Enderjado/Thesis-App` stays private as the archive. Site: `https://edtechstack.github.io/paper-writer/`.
- **R4: no SignPath** (not needed). **R5:** PRs welcome, no CLA, no DCO. **R6:** small GitHub Pages site.
  **R7:** no donations / `FUNDING.yml`.
- **No third-party paper content in the repo**: demo world, tests and fixtures use **invented** papers, authors,
  abstracts, quotes and highlights. `fixtures/fetch.sh` (downloads arXiv PDFs) is deleted. Open-licensed template
  and sample documents (`templates/*`, `fixtures/latex/*` with their LICENSE/SOURCE files) stay under their licenses,
  but bibliography entries we wrote ourselves become fictional too.
- The Münster template (MIT, Florian Bohlken) is fine under our license: keep its copyright + license text (already
  in `templates/uni-ms-thesis/LICENSE-upstream.md`), list it in Acknowledgements; the university logo stays removed.
- Rename keeps existing data: **one-time migration** on first launch (data folder, keychain items, WebKit storage,
  old GitHub topic still recognised).
- Paper designs keep the old real paper names; app snapshots may differ from artboards **in text only**.
- Run scope: build + review, then pause. Keys, GitHub App rename, new repo, public flip and `v0.9.0-rc.1` happen
  afterwards with the owner, step by step (`docs/plan/07-launch-checklist.md`).

## Shared rules
- **Read order**: `CLAUDE.md`, `docs/plan/00-overview.md`, `docs/plan/07-release-open-source.md`, this brief, your
  slice prompt.
- **Product constants** live in `crates/core/src/product.rs` (contract commit): `NAME = "Paper Writer"`,
  `BUNDLE_ID`, `BINARY = "paper-writer"`, `REPO = "EdTechStack/paper-writer"`, `REPO_URL`, `SITE_URL`,
  `DOCS_URL` (`SITE_URL` + `docs/`), `DISCUSSIONS_URL`, `ISSUES_NEW_URL`, `GITHUB_TOPIC = "paper-writer"`,
  `LEGACY_NAME = "Thesis Writer"`, `LEGACY_BUNDLE_ID = "app.thesiswriter.desktop"`,
  `LEGACY_GITHUB_TOPIC = "thesis-writer"`. Rust code uses these; never repeat the strings. The UI gets them via
  `app_about` (no hard-coded URLs in TS except tests).
- **Names that do NOT change** (on-disk contracts): `thesis.toml`, `.thesis/`, the default projects folder `~/Thesis`,
  crate names, `tw-*` prefixes, env vars `TW_*`, URL schemes `tw*:`. Anything the app *reads back* that contained
  the old name (e.g. the `.bib` header "% Managed by Thesis Writer", the GitHub repo topic, keychain service) must
  accept the legacy value forever.
- **Bug report form seam**: `.github/ISSUE_TEMPLATE/bug_report.yml` field ids `version`, `os`, `engine` (input
  fields, so `?template=bug_report.yml&version=…&os=…&engine=…` prefills them). `about-help` builds that URL;
  `repo` owns the form.
- **Components hosting** (same repo): component releases are tagged `components-YYYY.MM.N` and created with
  `--latest=false` (app releases own "latest", so `releases/latest/download/latest.json` is the updater endpoint).
  The workflow also updates a fixed release `components-current` (assets `components.json` + `.minisig` only,
  replaced with `--clobber`, never "latest"). The app fetches
  `https://github.com/EdTechStack/paper-writer/releases/download/components-current/components.json`; archive URLs
  inside the manifest point at the versioned release. `TW_RELEASES_REPO` build var is dropped (constant).
- **Updater endpoint**: `https://github.com/EdTechStack/paper-writer/releases/latest/download/latest.json`. Public key
  in `tauri.conf.json` `plugins.updater.pubkey`; placeholder until the owner makes the key → updater reports
  "not configured" and stays quiet (no errors, no row noise).
- **Demo data lives in the backend** (`fixtures/demo` = crate `tw-demo`); the UI never hard-codes demo content.
- **Store migrations**: none expected. If one is needed: `rename` = `0011`, `updater` = `0012`.
- **IPC**: commands are already registered by the contract commit; slices fill the bodies. New ones go into
  `specta_builder()` + `cargo bindings`; never hand-edit `ui/src/ipc/bindings.ts`. Commands stay thin.
- **No private `CARGO_TARGET_DIR`**: use the shared one from env.sh (disk is tight). Never copy it.
- **Commits**: after every working step, plain message, compiling states only. Push to your slice branch.
- **Checks before reporting**: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, tests of
  the crates you touched; UI-touching slices also `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`.
- No network side effects: never create GitHub repos, releases, tags, labels, secrets or settings; never push tags.
  Scripts that do such things get a `--dry-run` default and are only *written* and tested in dry-run.
- `LATER(issue-8)` / `LATER(issue-9)` only. No `LATER(issue-7)` may remain.

## Design (Paper file "Thesis App")
One design agent, groups in this order. Place the new boards in a new row below the latest (Issue 6c) row on the
page that holds the Issue 6/6b/6c boards. Duplicate the closest existing artboard. Product name in all new boards:
**Paper Writer**; icon = the current `@_` app icon (Issue 6c). Codes are proposals; check they are unused.
### Group A: in the app
1. **13A About window** (small native-styled window, like macOS About panels; not the 1520×930 frame): icon 96,
   "Paper Writer", "Version 0.9.0 (rc.1)", engines line "Typst 0.15.1 · TeX Live 2026" (side frame: TeX not
   installed → "LaTeX not installed"), links Website · GitHub · Acknowledgements, a muted line
   "Free and open source · MIT or Apache 2.0". Note the window size.
2. **13B Acknowledgements**: where it opens (inside the About window as a second page, or its own window, your
   call, note why), grouped list (App · Interface · Fonts · Templates · Tools), each row name + version + license
   tag, a search field, and the license-text detail state.
3. **10A-update Settings › General, update row** (duplicate 10A General): states in side frames: up to date
   ("Paper Writer is up to date · Checked today at 09:12", "Check Now"), checking, downloading (quiet progress),
   **ready** ("Update available · v0.9.1" + "Restart to Update" button + "What's new" link), error ("Couldn't check for
   updates. Try again later." + Retry). Plus a crop of the sidebar showing the **subtle dot on the gear** when an
   update is ready. Never modal, never interrupts writing.
4. **13C Typst Basics** and **13D LaTeX Basics** sheets (follow the Keyboard Shortcuts sheet, 12A): a short two-column
   quick reference (what you want → what you type: headings, emphasis, lists, citation, figure, table, math inline/
   block, footnote, label/reference, page break), and a link "Typst documentation ↗" / "LaTeX documentation ↗".
### Group B: outside the app
5. **14A DMG window** (600×400 Finder window, as seen when the DMG opens): background art in the design's soft blue
   gradient, app icon left, Applications folder right, a light arrow, a small line "Drag Paper Writer to
   Applications". Mark which parts are the background image (Finder draws the icons and labels).
6. **15A Website landing page** (desktop 1440 wide + a 390 wide mobile frame): hero (icon, "Paper Writer",
   one-line pitch, **Download for Mac** button, "macOS 14 or later · Apple silicon and Intel", "Windows and Linux
   are coming"), large app screenshot (use an existing window artboard), features (Typst + LaTeX, research library &
   reader, version history, GitHub backup, export), "First start" 3 steps (Open → System Settings › Privacy & Security
   › Open Anyway), privacy ("No telemetry. Nothing leaves your computer except what you choose to back up."), FAQ,
   footer (GitHub, Discussions, License, Acknowledgements). Calm, native, light; same tokens and DM Sans as the app.
7. **15B Docs page** (desktop): the user-docs article layout (left nav: Getting started, Typst basics, LaTeX basics,
   Importing, GitHub backup, Exporting, Troubleshooting, FAQ; article column with headings, a screenshot, a note box).
8. **15C Social preview** 1280×640: icon + name + pitch + app screenshot.

**Approved 2026-12-10 (gate 2), app boards + DMG.** File "Thesis App" (`01M6KMWEXRH83MJCS6E719RBDK`), page
**"Consistency pass"**, row at y ≈ 14400. Node = the window/stage to pull values from (board id in brackets; side
frames on the board hold states and behaviour notes: follow them). PNGs: `shanghai/.context/07/design/<code>.png`
(+ `<code>-board.png`). Owner notes: Updates is the first section of General with a "Check for updates
automatically" toggle (off = no launch/daily check); the gear dot is the only signal outside Settings.
| Code | Title | Node (board) | Slice |
|---|---|---|---|
| 13A | About Paper Writer (300×294, + LaTeX not installed) | a2OOD (a2OOC) | about-help |
| 13B | Acknowledgements (own window 780×560, search, license text) | a2OQO (a2OQN) | about-help |
| 13C | Typst Basics sheet | a2PD0 (a2PCZ) | about-help |
| 13D | LaTeX Basics sheet | a2PUT (a2PUS) | about-help |
| 10A-update | Settings › General, Updates section + states + gear dot | a2OWY (a2OWX) | updater |
| 14A | DMG window (background image alone: a2Q6X, `14A-bg.png`) | a2Q5Z | release |

**Website (15A/15B/15C) not approved: the owner designs the site later.** The drawn boards (15A a2Q7T, 15A mobile
a2RCB, 15B a2RG3, 15C a2RIS) are drafts only. `docs-site` builds **content only**: README, `docs/user`,
ARCHITECTURE.md, the Pages workflow and a plain unstyled site skeleton (no social preview image).

## Slices
Worktrees `~/conductor/workspaces/thesis-app/07-<slice>`, branches `07/<slice>`. Every slice merges the lead branch
first (it has the contract commit). Merge order into the lead: rename → fictional → release → updater →
about-help → repo → docs-site.

### Wave 1a (no UI design needed; start with the design agent)
**rename** — Thesis Writer → Paper Writer everywhere + one-time migration.
- Owns: every *existing* occurrence of the product name in code, UI copy (`ui/src/i18n/**`), tests, scripts, the
  bundle/product fields of `crates/app/tauri.conf.json` (`productName`, `identifier`, window `title`,
  `shortDescription`), `[[bin]]` name in `crates/app/Cargo.toml`, `CLAUDE.md`, `docs/plan/00-overview.md` +
  active plan docs (historical issue files: replace the name too; add one line to the overview "Renamed from Thesis
  Writer on 2026-12-09"), the dock tile plugin names, notification/app-icon `Distributed` names,
  `crates/app/src/migrate_legacy.rs` (new), `crates/core/src/paths.rs`, keychain service constants, GitHub topic and
  app slug in `crates/github` (slug becomes `paper-writer`; the owner renames the GitHub App before release).
- Migration (runs once at startup, before the store opens and before any webview exists; idempotent; marker file
  `<data>/.migrated-from-thesis-writer`; never deletes the old data until the move succeeded; logs what it did):
  move `~/Library/Application Support/Thesis Writer` → `…/Paper Writer` when the new one doesn't exist; keychain
  items of service "Thesis Writer" (GitHub tokens, Overleaf token) copied to "Paper Writer" then removed; WebKit
  storage `~/Library/WebKit/app.thesiswriter.desktop` → `~/Library/WebKit/io.github.edtechstack.paperwriter` (copy,
  best effort); any `NSUserDefaults` keys the app writes (check `app_icon.rs`) copied from the old domain. Old logs are
  left alone. Remote projects list finds repos with topic `paper-writer` **or** `thesis-writer`; new repos get
  `paper-writer`.
- Acceptance: unit tests on temp dirs for the folder move (fresh, already migrated, both exist → keep new, partial
  failure leaves old intact); keychain move with the in-memory token store; topic query includes both; grep proof in
  the report: `git grep -i "thesis writer\|thesiswriter\|thesis-writer"` only hits legacy constants, migration code,
  tests of it and the overview's rename note. App starts in `--demo` with the new name in menu/title.

**fictional** — no third-party paper content anywhere.
- Owns: `fixtures/demo/**` (seed, research catalog, notes, highlights, design-data, demo project chapters + bibs),
  `fixtures/http/**` (recorded arXiv/Crossref/DOI replies → synthetic replies with the same shape), `fixtures/zotero/**`,
  `fixtures/latex/**` bibs we wrote, `templates/*/scaffold/refs.bib`, test fixtures and test strings in
  `crates/**/tests` + `crates/**/src/**/tests*` + `ui/src/**/__tests__`, gallery/dev data in `ui/src/dev` and
  `ui/src/components/gallery`, paper names in `docs/plan/*`; deletes `fixtures/fetch.sh` and the "fetched PDF" path in
  `fixtures/demo/research/pdf.rs` (generated placeholder PDFs only).
- First commit: `fixtures/demo/research/FICTIONAL.md`, the mapping old citekey → new fictional paper (title, authors,
  year, venue), used everywhere. Keep each fictional title about as long as the original so layouts stay similar;
  keep the topic (retrieval-augmented generation) so the demo story still reads naturally. Authors: invented,
  plausible, diverse names, no real researchers. DOIs use the Crossref test prefix `10.5555/`; arXiv-like ids use
  `9912.xxxxx`. Quotes/highlights/abstracts: newly written text.
- Acceptance: `git grep -iE` for every old citekey, real title and real author surname of the mapping returns
  nothing (proof in the report); all Rust and UI tests pass; `--demo --fresh` seeds; snapshots 01A, 01S, 03A, 07A
  look like before except for text.

**release** — the release pipeline, macOS now, three-platform shaped.
- Owns: `.github/workflows/**` except `pages.yml`, `.github/dependabot.yml`, `crates/xtask/**` (new `release`
  subcommand + `dmg` art rendering added to the icons pipeline), `crates/app/tauri.conf.json` `bundle.*` (except
  product fields) and `plugins.updater` (endpoint, placeholder pubkey, `createUpdaterArtifacts`), entitlements
  file, `crates/app/icons/src/dmg-background.svg` (from approved 14A, rendered @1x/@2x by `cargo xtask icons`),
  `crates/components/src/pubkey.rs` URL logic (`components-current`, constant repo), `components/**` publish scripts,
  `CHANGELOG.md` (Keep a Changelog; "Unreleased" section listing this release's features in user words),
  `deny.toml` (licenses allow-list + advisories; `cargo deny check` job), `bench.yml` nightly schedule back on.
- Behaviour: `release-app.yml` on tag `v*`: matrix with one row (macOS universal aarch64+x86_64, Xcode 26+ for
  `actool`), ad-hoc signing (`bundle.macOS.signingIdentity = "-"`, PDFium dylib signed too, verify with
  `codesign --verify --deep --strict`), DMG with the 14A background, window 600×400; DMG ≤ 18 MB enforced;
  updater artifacts signed with `TAURI_SIGNING_*`; `latest.json`; `SHA256SUMS`; `actions/attest-build-provenance`;
  a **draft** release whose notes come from the CHANGELOG section + the macOS "Open Anyway" steps (template in
  `.github/release-notes-macos.md`). `release-components.yml`: same repo, tags `components-YYYY.MM.N`,
  `--latest=false`, updates `components-current`, SHA256SUMS + attestation, minisign. `cargo xtask release
  <version>` bumps `Cargo.toml` workspace version / `tauri.conf.json` / `ui/package.json`, moves CHANGELOG
  "Unreleased" to the version with today's date, commits, tags `v<version>` — and pushes only with `--push`.
  CI: least-privilege `permissions:` per workflow, every action pinned to a full SHA (comment with the tag), one
  always-running `ci-summary` job (passes when expensive jobs were skipped on purpose), Issue 6 CI diet kept,
  secrets only in environment `release`.
- Acceptance: `actionlint` clean (install via brew if missing); `cargo xtask release 0.9.0-rc.1 --dry-run` prints the
  exact edits and the tag without changing anything, and a temp-repo test proves the real run edits/tags correctly;
  a local `cargo tauri build --target universal-apple-darwin` (or aarch64 if universal is too slow, say so) produces
  an ad-hoc signed `.app` + DMG with the background, size reported; `cargo deny check licenses` passes; components URL
  unit test.

### Wave 1b (after gate 2)
**updater** — in-app updates.
- Owns: `crates/app/src/services/updater.rs` (+ tests), `crates/app/src/commands/updater.rs`, `tauri-plugin-updater`
  + `tauri-plugin-process` deps and their init in `lib.rs` (only those lines), the Settings › General update row
  (`ui/src/features/settings/panes/General.tsx` + its CSS), the sidebar gear dot, `ui/src/features/updates/**` (new
  store), deep links `10A-update*`, demo states seeded from the backend (`--screen 10A-update-ready` etc. via a demo
  updater state, not UI constants).
- Behaviour: first check 3 s after launch once the app is idle (no keystroke for 3 s), then every 24 h while running;
  manual check from app menu "Check for Updates…" and the row's "Check Now"; download in the background when found;
  state machine `up_to_date | checking | downloading{progress} | ready{version, notes_url} | error{message} |
  not_configured` broadcast via `updater://changed`; "Restart to Update" installs + relaunches; nothing modal, no
  toast while the user types; dev builds and `--demo` never hit the network (demo uses seeded states;
  `TW_UPDATER_ENDPOINT` overrides the endpoint for a local test server). Last-check time persisted in settings.
  Setting "Check for updates automatically" (new `Settings` field, default on): off = no launch/daily check, manual
  checks still work. "What's new" opens the release page of that version.
- Acceptance: state machine + scheduler unit tests (idle gate, daily interval, no double checks, not-configured);
  a local test server test (endpoint override, `latest.json` with a newer version → `ready`; older → up to date;
  bad signature → error) using a test key generated in the test; snapshots `10A-update`, `10A-update-ready`,
  `10A-update-error` match 10A-update; the gear dot snapshot.

**about-help** — About, Acknowledgements, Help menu, license audit.
- Owns: `crates/app/src/commands/app.rs` about/help parts + `services/about.rs`, the About window (Tauri window
  label `about`, route `about`) and Acknowledgements UI (`ui/src/features/about/**`), Typst/LaTeX basics sheets
  (`ui/src/features/help/**`), Help/app menu wiring in the UI (`registerAction` for the contract action ids),
  `about.toml` + `cargo xtask notices` (cargo-about for Rust, `license-checker`-style scan of `ui/` prod deps, plus
  the hand list: fonts (OFL), templates (Münster MIT, ACL, IEEEtran LPPL, …), TeX Live, PDFium BSD, libgit2
  GPLv2+linking exception, Typst Apache-2.0) → `THIRD_PARTY_NOTICES.md` (root) +
  `crates/app/resources/acknowledgements.json` (bundled, read by `app_acknowledgements`), deep links `13A`, `13B`,
  `13C`, `13D`.
- Behaviour: app menu "About Paper Writer" opens our About window (not the predefined panel); versions from
  `app_about` (app version, Typst engine version from the installed component or "not installed", TeX Live year or
  "LaTeX not installed"); Help › "Paper Writer Help" opens `DOCS_URL`, "Typst Basics", "LaTeX Basics", "Keyboard
  Shortcuts" (exists), "Report a Bug…" opens the prefilled bug form URL (version, `sw_vers` OS, engine of the
  current project or "none"; nothing sent automatically), "Discussions" opens `DISCUSSIONS_URL`. Links open in the
  browser via the opener plugin.
- Acceptance: notices generation test (JSON parses, every Cargo.lock package with a license present, no unknown
  licenses); bug URL builder test (encoding, length); `app_about` test with/without components; UI tests for the
  sheets and About; snapshots of the four deep links match the boards.

### Wave 2
**repo** — community files, repo scripts, privacy, launch checklist.
- Owns: `LICENSE-MIT`, `LICENSE-APACHE`, `license = "MIT OR Apache-2.0"` + `repository`/`homepage` in
  `[workspace.package]` (root `Cargo.toml`, each crate `license.workspace = true`) and `ui/package.json`,
  `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1; contact = GitHub's report flow + maintainers via
  a private Security Advisory-style channel; no private email), `SECURITY.md`, `SUPPORT.md`, `CITATION.cff`,
  `.github/ISSUE_TEMPLATE/{bug_report,template_request,config}.yml`, `.github/PULL_REQUEST_TEMPLATE.md`,
  `.github/CODEOWNERS`, `scripts/github-setup.sh` (labels, repo settings, topics, rulesets JSON, security features,
  Pages, environment `release`; `--dry-run` default prints the `gh` calls), `scripts/publish-public.sh` (orphan
  commit of the current tree → new remote; dry-run default), privacy scrub (personal paths → variables in
  `.claude/**`, `docs/plan/**`; rebuild `typst_syntax_bg.wasm` with `--remap-path-prefix` so it holds no home path),
  `gitleaks dir .` scan of the tree (report; any finding → stop and report, don't rotate), `docs/plan/owner-setup.md`
  final state, `docs/plan/07-launch-checklist.md` (every outward step in order, with exact commands: keys → secrets
  → GitHub App rename → create repo → publish-public → github-setup → Discussions categories + welcome post (manual)
  → Pages → components release → `v0.9.0-rc.1` → install via Open Anyway → `v0.9.0-rc.2` auto-update test (verifies
  an ad-hoc app replaces itself) → first public release + announcement).
- Acceptance: issue forms validate (schema check), `github-setup.sh --dry-run` output reviewed in the report, grep
  proof: no personal home paths, no personal email, no owner login in tracked files; gitleaks clean.

**docs-site** — architecture, user docs, website, README.
- Owns: `README.md` (public, non-technical first: pitch, screenshot, features, Download for Mac + Open Anyway steps,
  "Windows and Linux are coming", privacy, FAQ, links, credits; badges CI/release/license), `docs/ARCHITECTURE.md`
  (from overview §3–§6, final state incl. `latex-tools`, `latex-host`, `doc-tools`, IPC list, formats, components,
  security model, why no sandbox), `docs/user/*.md` (Getting started, Typst basics, LaTeX basics, Importing from
  Zotero/Overleaf, GitHub backup explained, Exporting for submission, Troubleshooting incl. logs + Gatekeeper, FAQ),
  `docs/site/**` (plain, unstyled skeleton: index with pitch + download link + first-start steps, docs nav; one
  minimal CSS file; the owner's site design replaces it later), `.github/workflows/pages.yml` (renders `docs/user`
  into the site), screenshots in `docs/site/assets/` (from deep-link snapshots of the fictional demo).
- Acceptance: link check over README, docs and site (local, `lychee --offline` for internal links + a list of external
  URLs in the report); site builds locally (the same command as the workflow); every docs page reachable from the nav.
