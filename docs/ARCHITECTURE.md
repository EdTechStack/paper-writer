# Paper Writer architecture

Paper Writer is a Tauri 2 desktop app: a Rust core that owns every piece of domain logic, and a
thin SolidJS/TypeScript view rendered by the system WebView (WebKit on macOS, WebView2 on Windows,
WebKitGTK on Linux). The first release is macOS; the same core is shaped for three platforms.

This document describes the final state of Issue 7: the crates, the IPC surface, the on-disk
formats, components, and the security model. It follows the plan
(`docs/plan/00-overview.md` §3–§6) and is checked against the code.

## 1. Process and threading model

- **Main thread** — Tauri event loop only. Never blocked by I/O, compilation or PDF work.
- **Tokio runtime** — every command is `async`. CPU-heavy work (PDF tiles, full-text indexing, diffs,
  cite-key scans) runs on `spawn_blocking` or a rayon pool.
- **SQLite actor** — one writer connection (WAL) plus a small read pool. Migrations are embedded SQL
  files; the database is a rebuildable index.
- **Engine host** — one `tw-typst-engine` process per open project (at most two; the least recently
  used is stopped). Requests are pipelined; compile requests are coalesced so only the latest
  pending build runs. A compiler crash never takes down the UI.
- **File watcher** — `notify` with a 150 ms debounce on the open project, reconciled with open editor
  buffers (`fs://changed`).
- **Git** — `git2` (libgit2) for local history, diff, restore and push. Commits and pushes run off the
  UI thread.
- **PDF** — PDFium renders page tiles and the text layer in blocking tasks with timeouts. PDFs are
  treated as untrusted input.

The Typst engine speaks a versioned wire protocol (`engine-protocol`, `PROTOCOL_VERSION = 3`:
length-prefixed postcard frames over stdin/stdout). The same request/response surface is used by
`latex-host`, which runs TeX as an ordinary child process and converts its log and PDF into the same
events.

## 2. Crates

Every crate in `crates/`, as it exists today:

| Crate | Package | Responsibility |
|---|---|---|
| `app` | `app` | Tauri host: commands, events, menus, windows, custom URI schemes, background services (`paper-writer` binary; `export-bindings` for IPC). |
| `components` | `components` | On-demand components: manifest, resumable download, SHA-256 + minisign verification, atomic unpack, install registry. |
| `core` | `tw-core` | Domain types, ids, errors, project layout and `thesis.toml`, settings, profile, product constants. |
| `doc-tools` | `doc-tools` | Engine-neutral document helpers; dispatches to `typst-tools` or `latex-tools` by language. |
| `engine-host` | `engine-host` | Spawns and supervises `tw-typst-engine`, typed client, request coalescing, crash restart. |
| `engine-protocol` | `engine-protocol` | Engine IPC: request/response enums, framing, protocol version. |
| `github` | `github` | GitHub App device flow, REST calls, repository operations, Keychain storage. |
| `latex-host` | `latex-host` | Runs pdfLaTeX/XeLaTeX/LuaLaTeX: passes, log → diagnostics, PDF pages, SyncTeX. |
| `latex-tools` | `latex-tools` | Lossless, error-tolerant LaTeX tokenizer: outline, cite scan, labels, includes, word count, prose runs, completion. |
| `library` | `library` | Papers, metadata resolvers, import (PDF/DOI/arXiv/BibTeX/Zotero), cite keys, `refs.bib` sync, citation health. |
| `notes` | `notes` | Markdown notes with TOML frontmatter, anchors, backlinks. |
| `pdf` | `pdf` | PDFium wrapper: tiles, text layer, metadata, DOI/arXiv detection, thumbnails. |
| `screen-diff` | `screen-diff` | Perceptual screenshot diff (SSIM/DSSIM, masks, heatmap) for the design harness. Development tool only. |
| `search` | `search` | Command palette aggregation, nucleo fuzzy matching, FTS queries. |
| `spell` | `spell` | spellbook (pure-Rust Hunspell) with Typst-aware tokenization. |
| `store` | `store` | SQLite + FTS5 index, migrations, project registry, file watcher. |
| `templates` | `templates` | Template package format, registry, config schema, form ⇄ Typst AST bridge, university matching. |
| `typst-engine` | `typst-engine` | `tw-typst-engine` sidecar binary, built and released per Typst version (0.15.1 today). |
| `typst-syntax-wasm` | `typst-syntax-wasm` | wasm-bindgen wrapper around `typst-syntax` for editor highlighting and folding. |
| `typst-tools` | `typst-tools` | `typst-syntax` helpers: outline, cite scan, word count, AST-precise edits, diff markup. |
| `vcs` | `vcs` | git2: init, autosave, versions, milestones, diff, restore, history areas, push/pull. |
| `xtask` | `xtask` | Repo tasks (`cargo xtask icons`, `release`, `notices`) used by developers and CI. |

The UI is `ui/` (SolidJS + TypeScript + Vite), split into `ipc/`, `design/`, `components/`, `shell/`
and `features/`. Design tokens are CSS variables; components use CSS Modules.

## 3. IPC

### 3.1 Conventions

- Commands live in `crates/app/src/commands/<domain>.rs`, are `#[tauri::command] #[specta::specta]
  async fn`, and are named `domain_verb` (`library_add_paper`, `engine_compile`). They return
  `Result<T, AppError>`.
- `AppError` is a serializable enum (`NotFound`, `Network`, `Invalid`, `Conflict`, `Engine`, `Io`,
  `Auth`, `Cancelled`, `Internal`) with a message and optional detail. The UI renders it inline;
  there are no `alert()` dialogs.
- Domain logic lives in the domain crates. Command functions stay thin: parse, call a service, map
  the result.
- Types derive `specta::Type`. `ui/src/ipc/bindings.ts` is generated by `cargo bindings` and must not
  be edited by hand; CI fails when it is stale.
- Events (Rust → UI) are typed and named `domain://what`. Payloads are small; large data is fetched
  with a command or a URI scheme.
- Channels (`tauri::ipc::Channel<T>`) stream progress tied to one request (downloads, imports,
  clones).
- UI stores are mirrors of Rust state. Mutations are optimistic: update the store, invoke, roll back
  on error.
- Paths are project-relative with `/`; text positions are UTF-16 code units in the UI and bytes in
  the engine protocol (converted in one place); pages are 0-based; page hashes are 32-char hex.

### 3.2 Commands

Generated from `ui/src/ipc/bindings.ts` with `node scripts/ipc-doc.mjs`:

**app** — `app_about`, `app_acknowledgements`, `app_bootstrap`, `app_bootstrap_cache`, `app_interactive`, `app_ready`

**settings** — `settings_get`, `settings_update`

**profile** — `profile_get`, `profile_update`

**projects** — `projects_archive`, `projects_create`, `projects_import_folder`, `projects_list`, `projects_locate`, `projects_open`, `projects_remove`, `projects_reveal_in_finder`, `projects_set_status`

**components** — `components_cancel`, `components_install`, `components_plan`, `components_remove`, `components_status`

**templates** — `templates_import`, `templates_list`, `templates_match_university`, `templates_reveal_folder`

**write** — `write_close`, `write_open`, `write_ui_state_set`

**doc** — `doc_add_figure`, `doc_close`, `doc_create_file`, `doc_edit`, `doc_list_files`, `doc_open`, `doc_replace_text`, `doc_resolve_conflict`, `doc_save`

**engine** — `engine_compile`, `engine_complete`, `engine_definition`, `engine_document_info`, `engine_fonts`, `engine_jump_from_click`, `engine_jump_from_cursor`, `engine_page_text`, `engine_pin_version`, `engine_restart`, `engine_tooltip`, `engine_versions`, `engine_viewport`

**outline** — `outline_create_chapter`, `outline_delete_chapter`, `outline_get`, `outline_move`, `outline_rename_chapter`, `outline_set_done`, `outline_set_target`

**frontmatter** — `frontmatter_get`, `frontmatter_set_compiler`, `frontmatter_set_field`, `frontmatter_set_front_matter`, `frontmatter_set_logo`, `frontmatter_set_typography`, `frontmatter_switch_template`, `frontmatter_template_options`

**files** — `files_create`, `files_import`, `files_open_default`, `files_quick_look`, `files_rename`, `files_reveal`, `files_trash`, `files_tree`

**spell** — `spell_add_word`, `spell_check`, `spell_ignore_word`, `spell_status`, `spell_suggest`

**export** — `export_open`, `export_overview`, `export_reexport_version`, `export_reveal`, `export_run`, `export_set_default_preset`

**bib** — `bib_entries`

**library** — `library_add_to_project`, `library_check_citekey`, `library_choose_pdf`, `library_collection_create`, `library_collection_delete`, `library_collection_update`, `library_collections`, `library_dismiss_version_notice`, `library_download_missing`, `library_download_pdf`, `library_export_bibtex`, `library_list`, `library_merge`, `library_paper`, `library_rebuild_index`, `library_remove`, `library_rename_citekey`, `library_set_collections`, `library_undo_remove`, `library_update_paper`

**reading** — `reading_progress`, `reading_queue`, `reading_reorder`, `reading_set_state`

**highlights** — `highlights_list`

**paper** — `paper_note_update`

**citations** — `citations_detail`, `citations_entry_get`, `citations_entry_save`, `citations_fix`, `citations_list`

**cite** — `cite_candidates`

**reader** — `reader_find`, `reader_open`, `reader_section_at`, `reader_text_layer`

**import** — `import_add`, `import_cancel`, `import_detect_zotero`, `import_lookup`, `import_paste`, `import_paths`, `import_retry`, `import_run`, `import_scan`

**notes** — `notes_list`, `notes_window_close`, `notes_window_is_open`, `notes_window_open`

**note** — `note_create`, `note_delete`, `note_export`, `note_get`, `note_move`, `note_relink`, `note_restore`, `note_save`, `note_titles`, `note_update`

**palette** — `palette_search`

**history** — `history_changed_files`, `history_compare_files`, `history_entry`, `history_file_text`, `history_latest_version`, `history_list`, `history_milestone_preview`, `history_notes_compare`, `history_papers_compare`, `history_restore`, `history_restore_preview`, `history_save_milestone`, `history_undo_restore`

**diff** — `diff_files`, `diff_render`, `diff_source`, `diff_stats`

**sync** — `sync_conflict_detail`, `sync_conflicts`, `sync_connect`, `sync_disconnect`, `sync_github_projects`, `sync_open_remote`, `sync_resolve`, `sync_reveal_git_folder`, `sync_set_backup`, `sync_settings`

**backup** — `backup_now`, `backup_status`

**github** — `github_access_url`, `github_account`, `github_cancel_sign_in`, `github_cancel_wait`, `github_check_name`, `github_create_repo`, `github_list_repos`, `github_open_url`, `github_sign_in`, `github_sign_out`, `github_wait_repo_access`

**overleaf** — `overleaf_clone`, `overleaf_discard`, `overleaf_forget_token`, `overleaf_import_zip`, `overleaf_token_saved`

**adopt** — `adopt_apply`, `adopt_detect`

**latex** — `latex_remove`, `latex_reveal_log`, `latex_set_auto_install`, `latex_status`, `latex_use_system`

**updater** — `updater_check`, `updater_restart`, `updater_status`

**help** — `help_bug_report_url`

**crash** — `crash_dismiss`, `crash_open_logs`, `crash_pending`, `crash_report_ui`

**recovery** — `recovery_dismiss_repair`, `recovery_repairs`, `recovery_reveal`

**pdf** — `pdf_cache_clear`, `pdf_cache_info`

**ui** — `ui_hint_mark_seen`, `ui_hints_seen`

**dev** — `dev_a11y_report`, `dev_a11y_target`, `dev_e2e_result`, `dev_key`, `dev_log`, `dev_native_drag`, `dev_perf_config`, `dev_perf_report`, `dev_perf_stats`, `dev_probe_autosave`, `dev_probe_stats`, `dev_screen_ready`, `dev_typing_report`

**highlight** — `highlight_create`, `highlight_delete`, `highlight_update`

**preview** — `preview_window_close`, `preview_window_is_open`, `preview_window_open`, `preview_window_state_get`, `preview_window_state_set`

236 commands in 43 domains. The `dev` commands are development aids used by scripts and
snapshots; the normal UI does not call them.

### 3.3 Events

`components://changed`, `doc://external`, `doc://patched`, `doc://saved`, `engine://compiled`,
`engine://package-progress`, `engine://status`, `export://finished`, `export://progress`,
`fs://changed`, `import://progress`, `library://changed`, `menu://action`, `notes://changed`,
`outline://changed`, `projects://changed`, `updater://changed`, `vcs://backup`, `vcs://history`,
`vcs://status`, `window://notes`, `window://open-paper`, `window://preview`, `write://cursor`,
`write://reveal`.

### 3.4 URI schemes

Large binary data never travels over IPC. Custom protocols serve it with cache headers:

| Scheme | Serves |
|---|---|
| `twpreview://<project>/<page>.svg?h=<hash>` | Compiled page, immutable by content hash. |
| `twpdf://<project>/<sha>/<page>/<scale>/<x>_<y>.png` | 512 px PDF tiles and `low.png` previews. |
| `twthumb://project/<id>` · `twthumb://paper/<project>/<sha>` | Project and paper thumbnails. |
| `twfile://<project>/<path>` | Read-only images and PDFs of an open project for the folder viewer; the path must stay inside the project. |

On Windows these become `http://<scheme>.localhost/…`. CSP allows exactly these schemes.

## 4. On-disk formats

### 4.1 App data

```text
~/Library/Application Support/Paper Writer/
├── app.db                  SQLite: registry, index, FTS5 (rebuildable)
├── settings.toml           user settings, including the app icon choice
├── profile.toml            name, university, field, degree, writing language
├── components/
│   ├── installed.toml      installed components, versions, hashes
│   ├── typst-engine/<ver>/ the sidecar for one Typst version
│   ├── fonts/thesis-<n>/   Libertinus, New Computer Modern, FreeMono
│   ├── styles/csl-<n>/     CSL styles and locales
│   ├── templates/<id>/<ver>/
│   ├── dicts/<lang>/       spell-check dictionaries
│   ├── packages/           Typst Universe package cache
│   └── cache/              font index, safe to delete
└── cache/                  thumbnails and PDF tiles (LRU, capped)

~/Library/Logs/Paper Writer/   rolling logs, 7 days; crash/ for crash reports
Keychain: services "Paper Writer GitHub" and "Paper Writer Overleaf" (Credential Manager on Windows, Secret Service keyring on Linux)
```

### 4.2 Project folder

A project is a normal folder and a git repository. Files are the truth; SQLite is only an index.

```text
<project>/
├── thesis.toml             manifest: id, title, kind, language, due, engine, template, outline, vcs, presets
├── main.typ | main.tex     entry file
├── template.typ            project template config (Typst templates; AST-edited by Document Settings)
├── chapters/               one file per chapter
├── refs.bib                managed bibliography, synced from the library
├── figures/
├── notes/                  Markdown + TOML frontmatter, anchors and backlinks
├── library/
│   ├── papers/<key>.toml   metadata, reading state, paper note, highlights
│   ├── collections.toml
│   └── pdf/<sha>.pdf       gitignored, stays on this Mac
├── exports/                gitignored; exported PDFs/zips and their index
├── .thesis/                gitignored; caches, autosave state, engine scratch, build logs
└── .gitignore              exports/, .thesis/, library/pdf/, .DS_Store
```

`thesis.toml` schema 1 (abridged):

```toml
schema = 1
id = "01JC8ZK6Q3…"
title = "When to Retrieve: Adaptive Retrieval for Grounded Language Generation"
short_title = "Retrieval-Augmented LMs"
kind = "masters-thesis"        # masters-thesis | bachelors-thesis | phd-dissertation | paper | seminar-report | expose
status = "writing"             # writing | submitted | archived
language = "en"                # en | de | en+de
field = "Computer Science"
due = 2027-02-14
page_limit = 80

[engine]
kind = "typst"                 # typst | latex
version = "0.15.1"             # pinned Typst version, or the LaTeX compiler in [engine.latex]
main = "main.typ"

[template]
id = "uni-ms-thesis"
version = "0.1.0+tw.1"
variant = "master"             # expose | bachelor | master

[outline]
chapters = [{ file = "chapters/01-introduction.typ", title = "Introduction", target_words = 2500 }]

[vcs]
remote = "https://github.com/<user>/<repo>.git"
backup = true

[[export.presets]]
id = "submission"
name = "University submission"
default = true
format = "pdf"                 # pdf | zip
standard = "pdf/a-2b"
```

History areas: **Writing** (everything not listed below), **Notes** (`notes/`), **Papers**
(`library/` without `pdf/`, plus `refs.bib`). Every commit touches one area.

A paper file (`library/papers/<key>.toml`) holds schema version, cite key, title, authors, year,
venue, entry type, DOI/arXiv/URL, abstract, collections, attachments and hashes, reading state,
queue position, the paper note (headline, relevance, summary, questions) and highlights with page,
rects, text-quote anchors and margin notes.

A note file (`notes/<ulid>-<slug>.md`) is Markdown with a TOML frontmatter block (`+++ … +++`):
id, title, kind, optional paper and page, pinned, tags, timestamps, and links to manuscript anchors
(exact quote + prefix/suffix + line hint). Anchors are re-resolved on load, never trusted as bare
line numbers.

### 4.3 Database

`app.db` is a rebuildable index: `projects`, `papers`, `highlights`, `notes`, `collections`,
`components`, `recent_files`, plus FTS5 tables for papers (title, authors, abstract, full text),
highlights, notes and the manuscript. Deleting `app.db` loses no user content; the app rebuilds it.

## 5. Components

The app bundle contains no compiler, thesis fonts, CSL styles or dictionaries. They are signed,
versioned **components**, installable on demand:

- **Manifest** — `components.json`, signed with minisign, hosted as the fixed GitHub release
  `components-current`. Archive URLs inside point at versioned `components-YYYY.MM.N` releases.
- **Install** — resumable HTTP download to a temp file, SHA-256 + minisign verification, atomic
  unpack by rename, record in `installed.toml`. At most three downloads in parallel. Progress is
  streamed over a channel.
- **Types** — Typst engine per version, thesis fonts, CSL styles, template packages, spelling
  dictionaries, and (for LaTeX) the managed TeX Live component `tex:<year>`.
- **Integrity** — unsigned manifests are accepted only in debug builds with
  `TW_COMPONENTS_MANIFEST` (or `TW_ALLOW_UNSIGNED_DEV=1`). Release builds verify the manifest and
  every archive; a failed check keeps the installed version.
- **LaTeX packages** — missing TeX packages are installed on demand into the managed TeX Live (or
  the user's own installation is used unchanged).

## 6. Security and privacy

- **No telemetry, no analytics, no crash upload.** Logs stay in `~/Library/Logs/Paper Writer`.
- **Network endpoints** — GitHub (auth, API, git), Crossref, arXiv, Unpaywall, Semantic Scholar, the
  components host, `packages.typst.org` (Typst packages), and the updater endpoint on GitHub. Calls
  happen for components, updates, GitHub actions the user starts, metadata/PDF lookups the user
  starts, and package downloads needed by a compile. The update check (daily, can be turned off)
  and the GitHub backup retry are the only scheduled calls; nothing is sent for analytics.
- **Credentials** — the GitHub App user token and the Overleaf token live in the macOS Keychain, the
  Windows Credential Manager or the Linux keyring (without one: in memory until you quit), never in files or logs. Git push uses the token through an in-memory credential callback.
- **Downloads** — every component is verified by SHA-256 and a minisign signature before use.
  Release assets are covered by `SHA256SUMS` and build-provenance attestations.
- **WebView** — capabilities restrict the file scope to project folders and app data; CSP is locked
  to `self` and the custom schemes; no remote content is loaded in the webview. External links open
  in the browser through the opener plugin.
- **PDFs and metadata** — PDFs are untrusted: PDFium renders in blocking tasks with timeouts. API
  metadata is rendered as text, never as HTML.
- **Updates** — the updater verifies Tauri signatures; the public key is compiled into the app. An
  unconfigured key leaves the updater quiet, with no network errors in the UI.

### Why there is no App Sandbox in v1

A sandbox would break the workflows the app exists for:

- Typst compiles read packages and write a preview cache; the engine is a separate process.
- LaTeX runs TeX Live, which reads and writes across a distribution tree, installs packages on
  demand, and follows `\input`/`\include` paths.
- Importing from Zotero reads `~/Zotero/zotero.sqlite` and the attached PDFs outside the app
  container.
- Git backup needs the project folder and its `.git` directory, and pushes over HTTPS.

The app is ad-hoc signed with the hardened runtime off, so it cannot claim the entitlements a
sandboxed build would need anyway. The security boundary is instead: a local, single-user app, no
remote web content, a locked CSP, a narrow capability set, verified downloads, and a Keychain-only
token. Sandboxing and notarization are a later packaging decision, not a v1 requirement.

## 7. Build, test and release

- Rust workspace with a pinned toolchain; UI with pnpm. `cargo fmt --all`, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test --workspace`; `pnpm -C ui typecheck`,
  `test`, `lint`.
- `cargo bindings` regenerates `ui/src/ipc/bindings.ts`.
- `cargo xtask release <version>` bumps versions, moves the changelog section, commits and tags.
  `release-app.yml` builds the universal macOS app (ad-hoc signed), DMG, updater artifacts,
  `SHA256SUMS` and attestations on a `v*` tag.
- `release-components.yml` publishes engine, fonts, styles, templates and dictionaries under
  `components-YYYY.MM.N` and updates `components-current`.
- `pages.yml` builds the website in `site/` (Astro) with the docs from `docs/user` and
  the roadmap from `ROADMAP.md`.
