# Issue 4: status

Each slice keeps its own section current (3–8 lines at the top: done · in progress · next · blockers ·
contract changes) and commits it with its work on `issue-4/<slice>` (pushed to origin). The lead merges them.
Brief: `docs/plan/04-agent-brief.md`. Seam map: `docs/plan/04-seams.md`.

## Lead log
- Lead branch: `pangyo/issue-4-implement`
- 2026-11-19: gap artboards designed in Paper (05C Save Version, 05D Sync conflict, 05E Shared read-only,
  10B Sync & Backup, 00I Shared with me, 00J Open from GitHub): **in design, not approved yet** — don't build them
  until this log says approved. Wave 1 (backend) launched: `vcs`, `sync`, `diffmark`, `seed`. Wave 2 after approval
  and the `vcs`/`sync` contracts: `history-ui`, `sync-ui`.
- 2026-11-20: **owner APPROVED all 6 gap artboards** (05C, 05D, 05E, 10B, 00I, 00J). Decisions accepted: demo now
  14:36 on 5 Nov; "Shared with me" = projects others shared with you; conflict sheet says "Other device".
  Wave 2 launched: `history-ui`, `sync-ui`.
- 2026-11-21: all 6 slices merged; `integrate` pass (demo history reproduces 05A, demo data moved from the UI to
  the seed, read-only preview, Re-export from vNN, first-paint parity with main) and a sync-ui lead-review pass
  (05D inline spans, 05E title + read-only chrome) merged. Lead fix: background refreshes never re-add a removed
  project. Full Rust + UI checks, smoke and all 12 Issue 4 deep links green on the lead branch. **Done → PR.**

## vcs
- **Contract stable** (bindings fresh; additive only): `history_list(projectId, filter, cursor, limit) → HistoryPage`,
  `history_entry`, `history_version_preview → VersionPreview`, `history_save_version(SaveVersionRequest) →
  SavedVersion`, `history_restore_preview(RestoreRequest) → RestorePreview`, `history_restore → RestoreResult{undoToken}`,
  `history_undo_restore`, `history_latest_version`, `history_changed_files`, `history_file_text`,
  `history_compare_files`; event `vcs://history` `HistoryChanged{projectId, kind, head, latestVersion}`.
- Done: `crates/vcs` (trailers/commit/history/milestone/restore, stale `index.lock` cleanup), `services/vcs`
  (fake-clock autosave policy + 5 s ticker with a pre-commit flush, version save, cached list, restore + byte-exact
  undo, library/import batches, ExportHooks incl. version-on-export, milestones, `built_from`, diffmark's
  `review_diff`), `app.db` `history` cache (0005), watcher/switch/quit/import hooks, palette/menu ids. Merged
  `diffmark` and the lead branch; titles + restore table/citation counts use `typst-tools::summarize`.
- Perf (release, serial, 232-commit demo): version save 45 ms (incl. milestone), autosave 44 ms, history cached
  first page 10 ms (cold 62 ms). Done: fmt/clippy/tests and UI checks green; merged the lead branch. No blockers.
  Final report in `.context/issue-4-vcs-report.md` (not committed).

## sync
- Branch `issue-4/sync-r` (push `HEAD:issue-4/sync`). **Contract unchanged** since the first commit; bindings fresh.
  Merged `vcs`, `diffmark`, `seed`, `history-ui` and the lead branch (protocol v4; engine `pangyo/…/tw-typst-engine`).
- Done: backup engine (hourly / on-version / off + milestones + quit 5 s budget, retry 1/5/15 min, offline queue,
  > 50 MB exclusion before versions and pushes, `.thesis/backup.json`), fetch / ff / 3-way merge / conflict
  `.thesis/sync.json` (never markers) + resolution (mine / theirs / both → two-parent merge + push), connect later /
  Change… / disconnect, collaborators + invites, shared-with-me cache (`<data>/shared-with-me.json`), clone on open
  (a cached clone registers without re-downloading), read-only share + local `.thesis/notes`, `vcs://backup` on every
  change; "backed up … ago" falls back to HEAD when this clone is level with GitHub.
- Checks: 18 sync service tests (17 + push-to-local-bare), 142 app lib tests, 31 vcs + 5 GitHub wiremock, clippy
  `-D warnings` clean on app/vcs/github, UI typecheck + 511 tests + lint 0 errors. Perf: backup-now run (exclude +
  settle + fetch + push to a local bare remote) **≈ 0.5 s**; quit push budget 5 s.
- Next: lead merges `seed`/`sync-ui` (consumers; not merged here). Blockers: none.

## diffmark
- Done: IPC contract `diff_files/stats/render/source` (+ DTOs incl. `blocks` pill and `compared` 05B text);
  sides = any git revision (`v23`, `milestone/v22`, sha, `HEAD`) or `"now"` (flushes open buffers).
- Done: `typst-tools::{diffmark,summarize}` (24 insta cases, all compile in `typst-engine/tests/diffmark.rs`).
- Done: `services/diff` — per-project idle-stopped diff engine (120 s) on `.thesis/diff/<sha>/`, overlays =
  marked sources + `tw-diff.typ`, `tw-mode=diff`, cache by (base, target, filter), change positions from v4
  `MarkerKind::Change`, `twpreview://<project>~diff~<base>~<target>/<n>.svg?h=`, Source fallback + note.
- Done: Supervisor review export through the same diff host (`tw-mode=review`) + `review_diff` hook (vcs
  `VersioningHooks`); unmarked editor export is the fallback. Engine v4 published at pangyo `.context/engine`.
- Tests/perf: `cargo test -p app --lib` 121 pass (5 diff/git incl. real-engine render + review PDF); first
  render 192 ms / 29 pp, cached 4 ms; no IPC changes since the contract commit; bindings fresh.
- Next: history-ui compares via `diff_render/diff_stats`; lead merge. Blockers: none.

## seed
- Done: 05A history in `fixtures/demo/history.rs` wired into `seed()` (v1–v24, import/library/autosave, milestone tags v20/v22 with export trailers, fake bare `<demo>/remote.git` pushed at 13:32Z); prior exports match the milestones; `SEED_NOW` 2026-11-05T13:36Z with the research clock shifted +3:36 (paper dates kept on their design day); 00I/05E shared data (`fixtures/demo/shared.rs`): read-only `jkeller/sparse-retrieval-legal-qa` clone in `~/Thesis` with `.thesis/share.toml`, local bare origin, cached collaborator list `<data>/shared-with-me.json` (`RemoteProjectList` shape, Mara + Jonas).
- Registry: shared-with-me projects are registered but excluded from All/Theses/Papers/Archive (00B 7/3/4/1/2, matching HUR-0); `Shared` = 1 (Jonas), 00I lists 2. Deep links prefer the user's own thesis (`screens.ts`).
- Tests (after merging lead): tw-demo 18, store 27, app 142 (4 vcs/export tests reset the deliberately dirty seed tree first), smoke PASS; UI typecheck/test (511)/lint 0 errors; bindings fresh.
- Re-snap: all 68 codes vs baseline; remaining diffs only compile-time text, thumbnail fade timing, 03E warm-cache page, and intended 06A/06A-more/09A/09B Issue 4 export changes (v25, milestone row, "diff v22"). Lead branch merged (7d02e96).

## history-ui
- Done: 05A History (timeline + autosave collapsing + infinite scroll, compare pane Rendered/Source with CodeMirror merge, chips/base picker/⌘-click, J/K + glass pill), 05B restore sheet + Undo toast, 05C Save Version popover (⌘S from any project view), sidebar v24 badge, editor changed-since-version dot, palette entries, deep links 05A/05B/05C.
- Merged `vcs`, `sync`, `diffmark` (protocol 4) and `seed`, then lead branch `pangyo/issue-4-implement`; bindings fresh. Tests: 511 UI tests (68 files) + `search` 7 tests; clippy `-p search` clean.
- Paper values applied and snapshotted in `.context/screens/issue-4/` (`05A.png`, `05B.png`, `05C.png`, `03A.png` for the editor dot).
- Remaining differences (producer data, not UI): diff stats show `+47 −7 / Change 1 of 7` (demo expects `+412 −36 / 4`); compare location `page 5` (expects `page 23`); restore row `−21 words · +28 words` (expects `−412 words · −1 table · −2 citations`); subtitle `not backed up` (seed fake remote/last push); Thesis filter lists notes-only v21; 05C hint wraps to two lines.
- Next: lead merge/review only; no blockers.

## integrate
- Branch `issue-4/integrate` at `origin/pangyo/issue-4-implement` (after lead merged vcs/sync/diffmark/seed/history-ui/sync-ui).
- Working through the 8 integration defects in order (05A demo numbers, 05B compared row, backup subtitle, Thesis
  filter, demo data in UI, 05E read-only preview + notes, first paint, re-export from vNN). Decisions land below as
  each is fixed.
- Done (1, 2): `diffmark` now numbers one change per changed **block** (a replacement is one change, not a
  delete+insert), so 05A says "Change 1 of 4". Chapter 3's seeded content (history-only v22→v23→v24) yields real
  `+640 −120`, `+88`, `+412 −36` word deltas, `1 table · 2 citations added`; trailers assert against the real diffs.
  05B uses `summarize::Stats::compared_text` of HEAD→target: "−412 words · −1 table · −2 citations". Frozen
  `--screen` runs no longer autosave/push on quit/leave, so snapshots stay deterministic. 03A keeps its 234-word
  visible draft; chapter 3's outline target grew so the home card stays at 60% (sidebar now 61%), and change 1 is on
  the real page 5 (the demo thesis is shorter than the design's).
- Done (3–6): seed writes `.thesis/backup.json` (13:32 push); the backend demo account counts as connected (no
  token); Thesis keeps only commits that touch thesis paths (v21 hidden). All UI demo fixtures are gone (`demo.ts`
  deleted): seed writes the 00J own-repo cache and `.thesis/collaborators.json`; the 05D deep link seeds a real
  conflict state (recorded base/ours/theirs blobs) and every other screen starts without it. Read-only sessions
  start the engine (preview works, `edit`/`apply_edits` rejected in Rust) and the shared clone carries the 46 notes.
  The seed indexes `notes/*.md` for every project (00B "All Notes" 97 on first paint); `All Notes` excludes shared
  clones like the other counts.
- Perf (7): same-method comparison on `origin/main` (throwaway worktree, own demo dir/port, shared target,
  `--screen 00B --snapshot`, warm debug): main 565–595 ms (n=4), branch 565–591 ms warm (n=6; first run 739 ms
  after a rebuild/Vite cold start). No Issue 4 startup regression. Earlier 611–628 readings were cold/noisy.
- Lead review fixes: the compare pane now waits for page layout, jumps to change 1 with a plain `scrollTop`
  (no spring offset) and only settles after that; 05A opens on Chapter 3, not the title page. The glass pill keeps
  Paper's `#FCFCFDD6`/blur/saturate/shadow tokens and layers the same token as a background image so the snapshot
  compositor (which drops backdrop blur) cannot show page text through it.
- Done (8): `export_reexport_version(projectId, version)` checks the version out under `.thesis/diff/<sha>` (the
  diff host's checkout + `open_for_project`/engine) and compiles a fresh PDF at the milestone tag's `Thesis-Export`
  path; the History PDF pill calls it when `export_file` is null, refreshes the list and opens the PDF. Test covers
  the seeded v22 milestone (deleted file recompiled, `%PDF`, >5 pages). Bindings fresh.

## sync-ui
- Branch `issue-4/sync-ui` (worktree `issue-4/sync-ui-r`), lead-merged and review-fixed. Integral slices:
  lead `integrate` now owns demo data (no `features/sync/demo.ts` / `Bootstrap.demo` branches).
- Done: 10B, cloud, 05D banner + review sheet, 05E read-only banner + local notes, 00I, 00J, New Project menu,
  onboarding link, `backup.now`, own counts. Review fixes: 05D word spans flow inline (source line breaks are
  normalised in the sync DTO); 05E shared project title comes from a remembered registry summary; read-only
  projects hide New chapter / Add figure / Export PDF; `version.save`/`export.pdf` are blocked (menu + palette)
  for read-only projects; editor/toC stays read-only.
- Screens: `.context/screens/issue-4/{05D,05E,10B,00I,00J,06A,09A,…}.png`. Remaining: 05D seed wording ends
  “critiques the passages it receives.” vs Paper “what it retrieves”; 05E shared clone history is v1 (seed), not
  Paper's v24; 09A/06A still show `Thesis_v25`/29 pages (backend next-version + demo compile).
- Checks: UI typecheck, 532 tests, lint 0 errors; `cargo fmt`, clippy -p app clean, `cargo test -p app --lib`
  147 passed / 1 ignored, bindings fresh. Contract changes: none.
