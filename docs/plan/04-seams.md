# Issue 4: seam map (where the code plugs in)

Read-only survey of `main` at 20cd0ce (Issue 3b merged), made before Issue 4 started. Line numbers drift; search by
symbol. Decisions that resolve the surprises below are in `04-agent-brief.md` ("Decisions").

## Surprises (conflicts with the issue text)
1. **No hook fires on project switch/leave.** `closeWriteSession` (`ui/src/features/write/session.ts`) is never
   called; write sessions flush only on quit (`crates/app/src/lib.rs` `RunEvent::Exit`) and on engine eviction
   (`services/write/mod.rs`). Switching projects only replaces the watcher (`services/projects.rs` `watch()`).
2. **One World per engine process.** `Request::Open` resets overlays (`engine-protocol`, `typst-engine/src/engine.rs`).
   A diff render needs a second `EngineHost` process (pattern: `services/thumbnails.rs` `EngineHosts`).
   Overlays need not exist on disk (`compat/world.rs` `set_overlay` falls back to `Source::new`), so `tw-diff.typ` can
   be injected. Files without overlay are read from `OpenProject.root` → render an old commit from a temp worktree
   (or overlay every `.typ`).
3. **Change positions are page-level only.** `DocumentInfo.labels: Vec<LabelInfo{name, kind, page}>`; `MarkerBox`
   (x/y/w/h) only for `tw-field:*`/`tw-part:*` (`compat/markers.rs`). `<tw-change-N>` positions need a new
   `MarkerKind` (protocol append-only; bump `PROTOCOL_VERSION`, now 3) — `compat/info.rs` `label_position` already
   computes exact positions.
4. **Demo clock vs 05A times.** `SEED_NOW = 2026-11-05T10:00:00Z` (`fixtures/demo/seed.rs`), frozen only in
   `--screen`/`--snapshot` (`state.rs`). 05A's v24 "today 14:32" is after it; Master's `edited` = 09:40Z; seeded
   exports (v22 16:20Z, v20 11:05Z) don't match 05A (17:45, 19:03).
5. **"Shared with me" means the opposite today.** Home filter `shared_with > 0` (`store/src/registry.rs`) = projects
   *I* shared. Issue 4 = repos where the user is a collaborator.
6. **GitHub crate gaps.** `GhUser` has no `id` (needed for the noreply email); no collaborators API, no
   `affiliation=collaborator`, no clone. Repo listing goes through installations (`service.rs` `list_repos`).
7. Small: the function is `typst_tools::count_words` (not `word_count`); `similar = "2"` is a workspace dep (used by
   `crates/notes`); `typst-tools` depends only on `typst-syntax`.

## 1. Write session / DocumentStore / reload / lifecycle
- `services/write/store.rs`: `Doc { rope, rev, dirty, disk_hash, conflict, journal }`, `replace_all(text)` (reloads),
  `DocumentStore { docs }`, `dirty_paths()`, `content_hash` (FNV; recognises own writes).
- `services/write/mod.rs`: `WriteSessions::{get, existing, remove, all, flush_all, on_fs_changed}`;
  `WriteSession { store: tokio::Mutex<DocumentStore>, frozen_now, notifier, engine }`;
  `text(path) -> (String, u64)`, `open_texts()`, `edit`, `apply_edits(path, Vec<ByteEdit>, EditOrigin)` (emits
  `doc://patched`; `EditOrigin = FrontMatter|Outline|QuickFix|Research` → add `Restore`), `save(Option<&str>)`,
  `flush()` ("before export / version save"), `handle_external(paths)` (clean buffer → `replace_all` + engine
  `SetFile` + `DocExternal{Reloaded}`; dirty → `conflict`; missing → `Deleted`) = **restore/pull reload path**,
  `resolve_conflict`, `engine()`, `stop_engine`, `run_timers` (500 ms debounce save, max 5 s → feed "editing
  activity" to the autosave policy), `open_session` (calls `projects::watch`), `close_session` (flush + stop).
- `commands/write.rs`: `DocSnapshot{path,text,rev,dirty,conflict}` ("tab dot until Issue 4"), `write_open`,
  `write_close`, `doc_save`.
- Watcher: `store/src/watch.rs` `ProjectWatcher::start` (150 ms debounce); `IGNORED_DIRS` incl. `.git`
  (`store/src/reindex.rs`).
- `services/projects.rs`: `watch()` fans out (library_index, search, write, notes, `fs_changed`, registry);
  `open()`; `create()` → `vcs::init` then `backup::spawn`; `import_folder` → `vcs::init`; `author()` builds
  `vcs::Author` from the profile.
- Quit: `lib.rs` `RunEvent::Exit` → `block_on(state.write.flush_all())` (add autosave commit + 5 s push budget).
  Startup: `lib.rs` `prepare()`; `.setup` (stale `index.lock` cleanup goes here).
- UI: `features/write/docs.ts` listens to `docPatched`/`docExternal`/`docSaved`; dirty dot `DocumentBar.tsx`
  (`props.dirty`) fed from `ManuscriptView.tsx` → becomes "changed since last version".

## 2. Engine
- `engine-host`: `EngineHost::new(EngineConfig::new(bin))`, `compile(rev)`, `call(Request)`, `shutdown`; `Mirror`
  replayed after a crash; `open_for_project(root, components_dir, font_dirs, system_fonts, inputs)`,
  `default_inputs()` = `{tw-mode: final}`, `render_thumbnail` (model for a standalone host).
- Protocol: `Request::{Open, SetFile{path, content}, Compile{rev}, ExportPdf, Update, SetInputs, RenderPages,
  DocumentInfo, PageText}`; `ExportPdf{out, standard, pages, inputs, ident}` (compiles with given inputs, restores
  editor inputs); `MarkerBox`/`MarkerKind{Field, Part}`; `DocumentInfo{labels, figures, cited_keys, body_words,
  markers, …}`.
- `typst-engine/src/compat/info.rs`: labels via `query_labelled`; `label_position` → reuse for `<tw-change-N>`.
- Export: `services/export.rs` `Job::export` → `session.flush()`, editor engine, `ExportPdf{inputs}`. Review overlays
  via `SetFile` would pollute the editor → use a separate host.
- Preview pages: `schemes.rs` `twpreview://<project-id>/<page>.svg?h=<hash>` → `session.rendered_page`. Diff pages need
  their own key/scheme.
- Templates already support `tw-mode=review` (`templates/uni-ms-thesis/adapter/lib.typ` line numbers + wide margin;
  `templates/plain-report/lib.typ`). No `diff` mode yet.

## 3. ExportHooks (`services/export.rs`)
- Trait (default no-ops): `after_export(&ExportRecordDto)`, `review_diff(base) -> Option<Vec<(String,String)>>`,
  `next_version(root) -> Option<u32>`, `diff_base(root, diff_against) -> Option<String>`; `NoHooks`; `hooks()`
  (LATER: register in `AppState`). Hooks get no `AppState`/project id → widen signatures as needed.
- Call sites: `overview` (`diff_base`, `next_version`; `built_from` "built from current draft" LATER;
  `milestones_available: false` LATER), `prepare` (`next_version` → filename `{version}`; `save_milestone` /
  `milestone_name` / `review_diff` not wired), `Job::run` (`after_export` after the index write). **`review_diff` is
  never called.** Version-on-export must happen before the export (`Job::export` flushes).
- DTOs `commands/export.rs`: `ExportPresetDto.diff_against`, `ExportOverview.{built_from, milestones_available,
  next_version}`, `ExportOptions.{save_milestone, milestone_name}`.
- UI: `features/export/ExportSheet.tsx` "Save as milestone" row (when `milestones_available`), `model.ts`
  (`saveMilestone`, `toExportOptions`, `sheetMeta`), fixtures, screens 06A/06A-more/09A/09B.

## 4. typst-tools (`crates/typst-tools/src/lib.rs`, header: "Issue 4 adds diff markup here")
`Edit`/`apply_edits`, `Heading` + `headings`/`headings_of`, `count_words`, `references`, `Citation` +
`scan_citations`/`rename_citations`, `LabelDef`/`labels`, includes helpers, `rename_first_heading`; private `walk`,
`trailing_label`; `text.rs`: `plain_text`, `collect_prose`, `escape_markup`, `escape_string`. Add deps `similar`,
`insta` (dev).

## 5. GitHub
- `GithubService`: `account`, `is_connected`, `access_token` (refreshes), `check_name`, `access_url`,
  `create_repo(name, private) -> RepoSetup`, `wait_repo_access`, `list_repos` (installation repos).
- `api.rs`: `Api::req`, `user`, `get_repo`, `create_repo`, `set_topic` (`paper-writer`), `installations`,
  `installation_repos`. Missing: collaborators, `affiliation=collaborator`, search.
- `model.rs`: `GithubAccount{login, name, avatar_url, needs_reconnect}`, `RepoInfo{owner, name, private, clone_url,
  html_url, updated_at}`, `RepoSetup`, `RepoList`.
- `commands/github.rs`: `github_{account, sign_in, sign_out, check_name, create_repo, wait_repo_access, list_repos,
  access_url, open_url}`.
- `services/backup.rs`: `RemoteChoice`, `spawn` (emits `vcs_status` `creating-repo|pushing|pushed|failed|
  needs-access`), `run` (writes `manifest.vcs` from `PendingRepo`, then `vcs::push`), LATER at `needs-access`.
- `crates/vcs/src/lib.rs`: `Author{name,email,time}`, `Credentials::github_token`, `init`, `set_remote`,
  `remote_url`, `head_message`, `push(root, creds)` (main + all tags), `VERSION_TRAILER`; tests push to a local bare.
- Onboarding: `features/onboarding/state.ts` (`autoBackup`, `versionOnExport`, `pendingRepo`), steps
  `GithubConnected.tsx`, `VersionControl.tsx`; consumed in `services/projects.rs` `remote_choice`.
- Settings › Account `panes/Account.tsx` `GithubSection` (no repository-access row).

## 6. Manifest and settings
- `manifest.rs`: `status: ProjectStatus{Writing, Submitted, Archived}`, `vcs: VcsConfig{remote, auto_backup:
  AutoBackup{Off, Hourly, OnVersion} ("on-version"), version_on_export}`, `ExportPreset.diff_against`, default review
  preset (`tw-mode=review`, `diff_against="last-milestone"`).
- `GITIGNORE = "exports/\n.thesis/\n.DS_Store\n"` (`core/src/project/mod.rs`); `Project::read_only()` = LaTeX only.
- `ProjectSummary.shared_with`, `ProjectFilter::Shared`; `settings.rs` `OnboardingState.pending_repo`, `PendingRepo`.
- `services/projects.rs` `set_status(state, id, ProjectStatus)` → "Mark project as submitted".

## 7. Store / app.db
`store/src/db.rs` `MIGRATIONS` (1 projects … 4 search) → add `(5, "history", include_str!("../migrations/
0005_history.sql"))`; `PRAGMA user_version`; never edit a shipped migration. `Store::{write, read}`; new module
`store/src/history.rs` like `store/src/notes.rs`. Registry `set_shared_with`, filter SQL.

## 8. Demo seed
`fixtures/demo/seed.rs`: `SEED_NOW`, `MASTERS_THESIS_ID`, `GITHUB_LOGIN`, `EMAIL`, `MASTERS_THESIS_FILES`,
`projects()` (Master's `edited 09:40Z`; "Evaluating RAG" `shared_with: 2`), `seed()` (per project write +
`vcs::init(Author{time: edited})` → history v20–v24 goes here), `masters_thesis_root`, `write_prior_exports`/
`PRIOR_EXPORTS`, tests check `head_message` has `Thesis-Version: 1`. Library/notes: `fixtures/demo/research/mod.rs`.
Demo dir `Paths::demo()` (`$TW_DEMO_DIR` or `$TMPDIR/tw-demo`) → fake remote `<root>/remote.git`. Chapter 3
`fixtures/demo/projects/masters-thesis/chapters/03-retrieval.typ` is already the v24 state (§3.1 l. 11, Table 3.1
l. 13–21 `<tab:granularity>`, §3.2 l. 42); 03E typo scenario at l. 24.

## 9. UI
- Sidebar `shell/Sidebar.tsx`: History item `count: pc("history")` ← `setProjectNav({counts: {history: "v24"}})`;
  footer avatar + name + gear (cloud indicator goes before the gear; `Sync` icon exists, no cloud icon).
- Router: `"history"` in `ProjectView`; no `registerView("project:history")` yet (`shell/Window.tsx` placeholder);
  pattern `features/export/index.ts` + import in `main.tsx`.
- Settings: `PaneId "sync"`, `registerSettingsPane`; `panes/Placeholders.tsx` `SyncPane` (local state only); deep
  links `registerScreen("10A-*")`, no `10A-sync`.
- Home `features/projects/ProjectsHome.tsx`: `shared: "Shared with me"`, "Submitted" pill, context menu
  "Mark as Submitted" (`actions.ts` `toggleSubmitted`), New Project button (no "Open from GitHub");
  `format.ts` "shared with N"; sidebar `home:shared`.
- Actions: `menu.rs` `version.save` ⌘S, `go.history` ⌘7; `shell/actions.ts` `ActionId`, `SHORTCUTS`, `KEYMAP`,
  `registerAction`; `version.save` currently hits the dev fallback (`shell/defaults.ts`).
- Palette: Rust `crates/search/src/providers.rs` `ACTIONS` (ids must match menu ids, test in `search/src/lib.rs`);
  UI-only `EXTRA_ACTIONS` (`features/palette/sections.ts`).
- `components/Toast.tsx` (`toast.show/update/dismiss`), `components/Sheet.tsx` (width 460 = Restore),
  `components/Popover.tsx`.
- `vcs://status` consumer: `shell/backupNotices.ts`.
- Read-only editor: `TypstEditor.tsx` `readOnly`, `DocumentBar.tsx` `readOnly`, `ManuscriptView.tsx` passes
  `session.info()?.read_only`. Only inline bar today: the disk-conflict bar in `TypstEditor.tsx`; banners go near the
  editor in `ManuscriptView.tsx`. Toolbar: `ManuscriptView.tsx` `useToolbar` (⌘S popover anchor).
  Seams: `features/write/seams.ts`.

## 10. Events and state
- `events.rs` `VcsStatus{project_id, state: String, message}` (`vcs://status`); `WriteEvent`; `DocSaved`.
- New events: `collect_events!` in `lib.rs`, emit via `Notifier` (+ `notify.rs` `TauriNotifier`), `cargo bindings`.
- `state.rs` `trait Notifier` — new methods need a default body (7 test notifiers implement it).
- `AppState { store, github, watcher, components, engines, write, library, import, notes, reader, search, notifier }`
  → add `vcs` (and `sync`) `Arc<…State>` with `Arc::default()`; `now()`/`frozen_now()`.
- Services in `services/mod.rs`, `blocking(f)` for git2; commands in `commands/mod.rs` + `collect_commands!`.

## 11. Existing History/Restore stubs
None beyond placeholders: sidebar item + "v24" copy, `Window.tsx` placeholder, hidden export milestone row,
`SyncPane` placeholder, onboarding copy, `FeatureHistory` icon. No 05A/05B/`10A-sync` deep links.
Library/import commit sources: `services/library.rs` `highlight_{create,update,delete}`, `paper_note_update`;
`services/import.rs` `run` / `run_staged`. No reader "close paper" command → 2 min idle timer.
