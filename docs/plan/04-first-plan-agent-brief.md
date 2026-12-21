# Issue 4: shared brief for all slice agents

You are one of several agents implementing **Issue 4 (History, Versions & GitHub Backup)** of Paper Writer in
parallel. This file is committed so it survives a lost workspace; live progress of every slice is in
`docs/plan/04-status.md`.

**Lead branch:** `pangyo/issue-4-implement` (Conductor may rename it; the current name is always the first line of the "Lead
log" in `docs/plan/04-status.md` on `origin`, or find it with `git ls-remote --heads origin 'pangyo/*'`).

## Read, in this order
1. `CLAUDE.md` (repo root): commands, layout, UI plumbing.
2. `docs/plan/00-overview.md`: §5 formats, §6 IPC, §7 tokens, §8 motion, §9 budgets.
3. `docs/plan/04-history-versioning-github.md` (THE issue; your slice row below says which parts are yours).
4. `docs/plan/04-seams.md`: where everything plugs in today (file + symbol), and 7 surprises. **Read it fully.**
5. Decisions below (they override the issue text where they differ).

## Decisions already made (don't re-litigate)
- **Contracts come from the backend slices, early.** There is no lead contract commit this time. `vcs` and `sync`
  must push their IPC DTOs + commands (stubs are fine: return empty data or `AppError` "Not available yet") +
  events + regenerated bindings **as their first commit** (within the first hour), and note the names in their
  status section. UI slices build against those. Keep shapes stable afterwards (additive changes only).
- **`crates/vcs` layout:** `vcs` slice splits `lib.rs` into modules in its first commit (`lib.rs` = re-exports;
  `repo.rs` init/author/lock cleanup, `trailers.rs`, `commit.rs` (autosave/version/library/import/restore commits),
  `history.rs` (revwalk paging + stats), `milestone.rs`, `restore.rs`, `remote.rs` = the existing `set_remote`,
  `remote_url`, `push`, `Credentials` moved verbatim). After that split, `remote.rs` (+ new `sync.rs`, `clone.rs`)
  belongs to `sync`, everything else to `vcs`. `sync` merges `origin/issue-4/vcs` as soon as the split is pushed.
- **Version model:** exactly issue §1. The initial commit "Create thesis" (`Thesis-Version: 1`, no `Thesis-Kind`) is
  v1 (a version). Next version = max `Thesis-Version` + 1 (cached in app.db `history`). Never stage `exports/`,
  `.thesis/`. Never rewrite history. Author per issue §1 (GitHub noreply needs the user id: `sync` adds `id` to
  `GhUser`/`GithubAccount`; until then fall back to `<login>@users.noreply.github.com`).
- **Autosave scheduler** lives in `services/vcs` (`VcsState`), fed by the write session's save timer (activity) and
  by explicit triggers: project switch/leave (add the missing hook in `services/projects.rs` `open`/`watch`, and
  have the UI call `write_close` when leaving a project), quit (`RunEvent::Exit`, after `flush_all`), before restore
  and before pull. Library/import commits: `services/library.rs` / `services/import.rs` call a one-line
  `state.vcs.note_activity(...)` hook; 2 min idle batching timer.
- **Rendered diff** (`diffmark` slice): `typst-tools::{summarize, diffmark}` as pure libraries (+ `tw-diff.typ`
  helper source as a const). Rendering uses a **separate `EngineHost` process** per project (idle-stopped, like
  `services/thumbnails.rs`), opened on a **temp checkout of the target commit** under `.thesis/diff/<sha>/` with
  overlays = marked sources + `tw-diff.typ`, inputs `tw-mode=diff`. Change positions: **protocol v4** adds
  `MarkerKind::Change` (x/y/page for `<tw-change-N>`, via `compat/info.rs` `label_position`), the `diffmark` slice
  bumps `PROTOCOL_VERSION`, the components manifest `protocol`, and republishes the engine at
  `pangyo/.context/engine/tw-typst-engine` (atomic `mv`). Pages are served under a diff key of the `twpreview`
  scheme (`twpreview://<project-id>~diff~<base>~<target>/<page>.svg`). Cache by (base, target). Fallback: Source
  diff + "Rendered view unavailable for this change".
- **Supervisor review export** uses the same diff host with `tw-mode=review`; `services/export.rs` `Job` exports
  through it when the preset has `diff_against`. `ExportHooks` signatures may be widened (pass `&AppState` /
  project id); `vcs` implements `next_version`, `diff_base`, `after_export`, version-on-export (before the export)
  and milestones; `diffmark` implements `review_diff`.
- **Backup status:** new event `vcs://backup` (`BackupStatusEvent { project_id, state: Idle|Pushing|Failed|
  NotConnected|LocalOnly, last_push_at, ahead_by, reason }`) + command `backup_status(project_id)`. `vcs://status`
  stays for the project-creation flow (`services/backup.rs`, `shell/backupNotices.ts`). Owned by `sync`.
- **Pull/merge conflicts:** never write conflict markers. `sync` keeps conflict state in `.thesis/sync.json`
  (files, base/ours/theirs blob ids, theirs commit); HEAD stays on the local commit (no MERGE_HEAD). Resolution
  (`keep mine | keep theirs | keep both` per file) builds the merged tree and commits a two-parent merge, then pushes.
- **Shared with me** (home filter `shared`) = repos where the user is a collaborator and that contain `thesis.toml`
  (`GET /user/repos?affiliation=collaborator`), cached; cloned on first open into `~/Thesis/<name>`; registry
  remembers `shared_by` (owner login) + `permission`. "shared with N" on cards keeps meaning "I invited N".
  Read-only (pull permission) → `Project::read_only()` true, editor read-only, banner 05E; "Add note" stores notes
  under `.thesis/notes/` (never pushed).
- **Demo clock:** 05A is the spec, so "now" in `--screen`/`--snapshot` becomes **5 Nov 2026, 14:36 local (Europe/
  Berlin = 13:36Z)**: `seed` moves `SEED_NOW` to `2026-11-05T13:36:00Z`, keeps every earlier deep link looking the
  same (shift relative seeds such as "edited just now", reading times, export times as needed) and re-snaps all
  existing codes to prove it. History per issue §7 (v20 milestone 28 Oct 19:03, import 28 Oct 09:41, library
  yesterday 10:20, v22 milestone yesterday 17:45 with "PDF · 38 pp", v23 today 11:02, autosave 13:10, v24 today
  14:32), "24 versions" in the subtitle (so v1…v19 exist as earlier history), fake remote
  `<demo dir>/remote.git` pushed at 14:32 ("backed up 4 min ago"). Prior exports match the milestones.
- Copy: plain language, never "commit", "push", "repository" outside Settings › Advanced/Repository rows.
  University of Münster, never TU Munich.

## Paper (design spec)
File `01M6KMWEXRH83MJCS6E719RBDK`, page `p-7-0` "Full Design". Approved artboards: 05A History `JHK-0` · 05B Restore
`MOQ-0` · 06A Export Sheet `JPG-0` · 09A Export `K6A-0` · 10A Settings `MOM-0` · 00B Projects `HUR-0` · 03A Write
`IN6-0` · 11E `QWN-0` / 11F `QWO-0`.
**Gated (new, awaiting owner approval; find by name with `get_basic_info`):** 05C History — Save Version (popover +
sidebar backup cloud) · 05D Sync conflict — Review (banner + sheet) · 05E Shared project — Read-only (banner) ·
10B Settings — Sync & Backup · 00I Shared with me · 00J Open from GitHub — Sheet. Build gated screens **only after**
the lead marks them approved in `docs/plan/04-status.md` (Lead log); until then build the data/plumbing.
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
export TW_DEV_PORT=<your port>  TW_DEMO_DIR=/tmp/tw-demo-4-<your slice>
```
- That engine is protocol v3. Once `diffmark` publishes v4 (status file says so), switch `TW_ENGINE_BIN` to
  `$HOME/conductor/workspaces/thesis-app/pangyo/.context/engine/tw-typst-engine` after merging
  `origin/issue-4/diffmark`.
- Shared cargo target: builds serialize on a lock (normal). Build only what you need (`cargo build -p app`,
  `cargo test -p <crate>`). Never `cargo clean`. Pitfall: a stale workspace-crate artifact from another worktree
  (bogus "missing field") → `touch` that crate's sources.
- `pnpm -C ui install` and `scripts/fetch-pdfium.sh` once in your worktree.
- Snapshots: `SNAP_DIR=.context/screens/issue-4 scripts/snap.sh <codes…>`; `--fresh` demo dirs after seed or
  migration changes. Keep your own Vite port; never kill other agents' processes.

## Robustness (the owner switches Claude accounts; sessions stop abruptly)
- **Commit after every meaningful step and push:** `git push -u origin issue-4/<slice>`. Only commit states that
  compile/typecheck (`WIP:` prefix is fine).
- Keep your section in `docs/plan/04-status.md` current (on your branch): 3–8 lines — done, in progress, next,
  blockers, contract changes. A fresh agent must be able to resume from `origin/issue-4/<slice>` + that section.
- Resume: `git fetch origin && git checkout -B issue-4/<slice> origin/issue-4/<slice>`, read your section, continue.

## Git workflow
- First: `git fetch origin && git checkout -B issue-4/<slice> origin/<lead branch>` (or resume as above).
- Merge producers when you depend on them (`git merge origin/issue-4/<producer>`), and the lead branch before
  finishing. Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Touch only files you own, plus minimal **additive** edits to shared registries (`crates/app/src/lib.rs` lists,
  `commands/mod.rs`, `services/mod.rs`, `state.rs` fields, `events.rs` appends, `Cargo.toml` deps, `ui/package.json`,
  `ui/src/design/icons/**` additions, one-line hooks).
- Do **not** open PRs or merge into the lead branch; the lead merges.

## Definition of done for a slice
- Your part implemented with tests; acceptance criteria you own (issue §8) checked with evidence (numbers for §8
  perf budgets: version save ≤ 150 ms, history first paint ≤ 100 ms cached, diff first render ≤ 1.5 s).
- `cargo fmt --all`, `cargo clippy -p <your crates> --all-targets -- -D warnings`, tests of crates you touched; UI:
  `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint` (0 errors). `cargo bindings` fresh.
- Screens you own: deep links registered, snapshots in `.context/screens/issue-4/` compared with Paper, remaining
  differences listed.
- No TODOs; later work = `// LATER(issue-5): …`. Remove every `LATER(issue-4)` marker you resolve.
- Final report (≤ 40 lines): done / not done, contract changes, test & perf numbers, screenshot paths, branch +
  last pushed sha.

## Who owns what
| Slice (`issue-4/…`) | Owns (exclusive) | Depends on | Deep links | Port |
|---|---|---|---|---|
| `vcs` | `crates/vcs/**` except `remote.rs`/`sync.rs`/`clone.rs`; `crates/store/migrations/0005_history.sql` + `store/src/history.rs`; `crates/app/src/services/vcs/**` (VcsState, autosave scheduler + policy w/ fake clock, version save, history list/cache, restore + undo, milestones, ExportHooks impl except `review_diff`, editor "changed since last version", project-switch/quit hooks, stale `index.lock` cleanup); `commands/history.rs`; events `vcs://history`; library/import activity hooks; palette actions in `crates/search/src/providers.rs` + `menu.rs` ids | (none) | (none) | 1491 |
| `sync` | `crates/vcs/src/{remote,sync,clone}.rs`; `crates/github/**` (user id, collaborators, collaborator repos, search, clone URL); `crates/app/src/services/{backup.rs,sync/**}` (backup policy hourly/on-version/off + milestone + quit 5 s budget, retry 1/5/15 min, offline queue, large-file > 50 MB exclusion, fetch/ff/merge/conflict state + resolution, open from GitHub, shared-with-me cache + clone on open, read-only mode, local notes for read-only, connect later = create repo + push all); `commands/sync.rs`; events `vcs://backup`; registry `shared_by`/`permission` (+ migration `0006_sharing.sql` if needed) | `vcs` (module split; merge early) | (none) | 1492 |
| `diffmark` | `crates/typst-tools/**` (`summarize`, `diffmark`, `tw-diff.typ`, insta snapshots ≥ 15 cases that compile); `crates/engine-protocol/**` + `crates/typst-engine/**` (protocol v4 `MarkerKind::Change`), components manifest `protocol`, engine republish; `crates/app/src/services/diff/**` (diff host, temp checkout, cache, page scheme key, change positions, stats for the pill + 05B "Compared with now"), `commands/diff.rs`; `review_diff` hook + review export path in `services/export.rs` | `vcs` (history/commit APIs; merge when needed) | (none) | 1493 |
| `seed` | `fixtures/demo/**` (git history per Decisions, fake bare remote, `SEED_NOW` move + keeping old screens identical, prior exports, shared-with-me demo data for 00I/05E: a cloned read-only project + cached collaborator repos), `crates/app/src/smoke*.rs` updates | `vcs` (commit/trailer API), `sync` (shared data shapes) | (none; re-snaps existing codes) | 1494 |
| `history-ui` | `ui/src/features/history/**` (05A timeline incl. autosave collapsing + infinite scroll, compare pane Rendered/Source (CodeMirror merge) + chips + base picker + ⌘-click compare + J/K + glass pill, 05B restore sheet + Undo toast, 05C Save Version popover (⌘S from any project view) + toasts), sidebar History badge, editor dot (`DocumentBar`), palette entries, `registerAction("version.save" …)` | `vcs`, `diffmark` | 05A, 05B, 05C | 1495 |
| `sync-ui` | `ui/src/features/sync/**` (10B pane replacing `SyncPane` placeholder, sidebar footer cloud indicator, 05D banner + sheet, 05E read-only banner, 00I Shared with me home view, 00J Open from GitHub sheet (+ New Project menu entry + onboarding "Open an existing project"), toasts), `ui/src/features/export/**` milestone row / "built from v24" / 09A "PDF · diff v22" / "Mark project as submitted" | `sync`, `vcs` | 10B, 05D, 05E, 00I, 00J, 06A, 09A | 1496 |
