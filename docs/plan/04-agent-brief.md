# Issue 4 (revised): agent brief

Spec: `docs/plan/04-history-versioning-github.md` (the revised file; it wins over PR #9 and 4b). Read
`CLAUDE.md` and `docs/plan/00-overview.md` first. Lead branch: `pretoria/history-redesign-remove-sharing`
(check with `git branch --show-current`; Conductor may rename it). It already contains PR #9 + Issue 4b
(`origin/issue-4b/lead` merged 2026-11-22). The result ships as one PR that replaces PR #9.

## Goal
Autosave per area (Writing / Notes / Papers), ⌘S = named milestone `vN`, history and restore per area, PDFs never in
git, quiet GitHub backup ~2 min after changes, sharing removed. History is redrawn from scratch: calm, minimal,
Apple-like, and each area's history looks like its home screen.

## Owner decisions (2026-11-22)
- Build everything in the spec (§1–§17), nothing cut.
- History layout: the content area looks like the area's own screen; the list of history points is a **slim column
  on the right** (inspector style). Segmented Writing | Notes | Papers stays in the toolbar.
- Entry: sidebar "History" (tabs) **and** a clock button in the Write, Notes, Library and Reader toolbars that opens
  the matching tab.
- Writing history ≈ Write screen (rendered page with change marks; Source toggle stays).
- Notes history ≈ Notes screen (list of notes changed at that point, note body with inline marks).
- Papers history ≈ Reader (real PDF page, new/edited/removed highlights marked in place, margin cards beside; a
  small switcher for the changed papers).
- Sharing removed from the app and from Paper (00I, 05E and every invite/collaborator/"Shared with me" element).

## Shared rules
- **Area map** lives only in `crates/vcs/src/area.rs` (`Area::{Writing, Notes, Papers}`, `Area::of(path) ->
  Option<Area>`, `Area::paths()`); everyone asks it. A commit touches exactly one area (except `sync` merges and
  `migrate`).
- Labels: milestone `v24`; other points `v24.k` counted **per area** (spec §3.3). Computed in `crates/vcs`, cached in
  `app.db` `history` table with an `area` column. UI never computes labels.
- Wording in UI: "milestone" (never "version" for the tier), "autosave", "Back up", "Only on this Mac",
  "PDF not on this Mac". Commit subjects start with the area ("Writing: …").
- `commands/*` stay thin; logic in `crates/vcs`, `crates/core` (`tw_core::project` owns `thesis.toml` incl.
  `Manifest::restore_writing_from`), `crates/library`, `app::services::*`.
- IPC: the lead commits the contract (DTOs + stub commands + bindings) before wave 1, see "Contract". Don't rename
  contract types; add fields only with the lead's OK (note it in your report).
- **Demo data is seeded in the backend (`tw-demo` / `fixtures/demo`), never hard-coded in the UI.**
- Every behaviour gets a test (Rust or vitest). No `TODO`; later work = `// LATER(issue-5): …` or
  `// LATER(cloud-backup): …`.
- Commit after every step; push your branch `04/<slice>` to origin.

## Contract
- **Lead (committed):** `crates/vcs/src/area.rs`: `vcs::Area { Writing, Notes, Papers }`, `Area::of(path)`,
  `pathspecs()`, `label()`, `key()`/`from_key()` (trailer `Thesis-Area: writing|notes|papers`). Use it; don't
  duplicate the map.
- **`vcs-areas`, first commit, pushed to `04/vcs-areas` within its first hour:** reshape the IPC in
  `commands/history.rs` (+ `lib.rs` registration, `cargo bindings`, compiling stubs where logic isn't done yet):
  `HistoryFilter` → `HistoryArea { Writing, Notes, Papers }` (no Everything); `HistoryKind { Autosave, Milestone,
  Import, Restore, Sync, Migrate, Other }` (no Version/Library; Progress is never listed); `HistoryEntry` gains
  `area`, `label` (`v24` / `v24.2`, per area) and drops `version`/`version_label`; `history_list(area, cursor,
  limit)`; `history_version_preview`/`history_save_version` → `history_milestone_preview` /
  `history_save_milestone(title, note)` (`MilestonePreview { has_changes, next_label, suggested_title,
  summary }`); `RestoreRequest { target, area, scope: RestoreScope }` with `RestoreScope { All, Paths(Vec<String>) }`
  (one chapter / one note / one paper file). Keep the 4b compare DTOs (`NotesCompareDto`, `PapersCompareDto`,
  file compare) unchanged. `restore-migrate` and `backup-sync` merge `04/vcs-areas` after that commit and before
  touching these files. Any later contract change: note it in your report.
- `backup-sync` owns `commands/sync.rs` DTOs (`BackupStatusEvent` keeps its name; `versions_backed_up` →
  `milestones_backed_up` only; `sync_set_auto_backup`/`sync_set_version_on_export` → `sync_set_backup(enabled)`).
- `pdfs` (wave 2) adds `AttachmentStatus { Present, Missing }` on the paper DTOs and commands
  `library_download_missing`, `library_download_pdf(citekey)`, `library_choose_pdf(citekey, path)`.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, groups in this order. Visual direction for the history group: minimal, quiet, native macOS
(think Pages/Keynote "Browse All Versions" and Notes/Preview inspectors): hairline separators instead of cards,
generous whitespace, one accent, change marks subtle (green underline for added, red strike for removed, as in
05A today), no badges unless they carry meaning, SF Pro typography with the app's tokens. Each area's content must
look like its home screen (03A, 07A, 02A) so the user feels "same place, earlier time".

### Group A: History redesign (redraw from scratch; keep codes)
1. **05A History — Writing**: content = Write-like page (rendered page with change marks, change-navigation pill,
   "Chapter 3 · page 23"), Rendered | Source toggle. Right column (~280 px): day groups, milestone rows (flag, title,
   `v24`, "PDF · 38 pp" where exported), autosave rows (subject, `v23.1`, "+88 words"), a collapsed run
   ("5 autosaves · +240 words"). Selected row = compared with the previous point; compare chip "v23 → v24" and
   "Restore v23…" live quietly in the content header. Toolbar: "History", subtitle "24 milestones · backed up to
   GitHub 4 min ago", segmented Writing | Notes | Papers, primary "Save Milestone…".
2. **05I History — Writing · Source**: same, Source mode (side-by-side or unified source diff, Write editor look).
3. **05F History — Notes**: Notes-like: left = notes changed at that point (Notes list row style, "Edited"/"New"/
   "Deleted" quietly), middle = selected note like 07A with inline added/removed marks; right = Notes timeline.
4. **05G History — Papers**: Reader-like: PDF page with highlights marked NEW / EDITED / REMOVED in place, margin cards
   on the side showing changed margin notes; small switcher "Tessera · 1 of 3" for the changed papers; right =
   Papers timeline.
5. **05H History — Papers · Added & removed papers**: point where papers were added/removed (Library-row style list,
   "Bring back" on a removed paper).
6. States (one artboard **05K History — States**, small frames side by side): empty history (new project, only
   "v1 Create thesis"), timeline loading, backup failed subtitle "· backup failed · Retry", "· only on this Mac",
   "· not backed up yet · Set up".
Delete the stray duplicate "05G History — Papers" artboard (the one that is not 1BBA-0) if it is unused.

### Group B: Restore + Save Milestone (same style)
7. **05B Restore — Writing**: spec §7 copy ("Restore your writing to v23?" …, "Only Chapter 3" choice).
8. **05J Restore — Notes** (this note / all notes) and **05L Restore — Papers** (this paper / whole paper list).
9. **05C Save Milestone**: popover per spec §5 (title prefilled + selected, optional note, summary
   "v25 · Writing +412 −36 words · 2 notes · 3 highlights"; disabled state "No changes since v24" as a small inset).

### Group C: Entry points
10. Add a clock button ("History") to the toolbar of **03A Write**, **07A Notes**, **01A Library**, **02A Read**,
    matching existing toolbar buttons. Sidebar History badge shows the latest milestone `v24`.

### Group D: Remove sharing
11. Delete **00I Shared with me** and **05E Shared project — Read-only**. Remove "Shared with me" from 00B and every
    sidebar, "shared with 2" card meta, invite/collaborator rows in 10B, and any other sharing UI (search the file
    for "Shared", "Invite", "collaborator", "Read-only").

### Group E: Backup and PDFs (rest of spec §14)
12. **10B Settings — Sync & Backup**: spec §9.3 (one "Back up to GitHub" switch, "Backed up 4 min ago", "Back up now",
    "What's backed up…", "Only on this Mac" explanation, no export toggle).
13. **06A Export Sheet** / **09A Export**: "Built from v24.3", "Save as milestone" row; 09A dropdown
    "changes since v22".
14. **11E / 11F** onboarding copy (spec §12); remove the export-version toggle.
15. **00C New Thesis — Sheet**: backup row "Back up to github.com/lena/<slug>" (on). New **00K Back up this project**
    sheet after create (reuse the 11F′ layout, "Later").
16. New **01J Library — PDFs not on this Mac** (row badge "PDF not on this Mac", toolbar "Download missing PDFs (12)").
17. New **02D Read — PDF not on this Mac** (placeholder with "Download again" / "Choose File…", highlights and margin
    notes still listed) and **02E Read — Different PDF version** (notice "This is a different version of the PDF.
    Highlights are placed by their text.", one "Not found in this PDF" highlight).

**Approved by the owner 2026-11-22** (code · title · artboard node id; PNGs in `.context/04/design/` of the lead
worktree). Owner answers: Papers history has no Changes | Paper toggle (the Reader-style view replaces it); the
restore sheet hides file names ("Only Chapter 3 · Retrieval Strategies"); GitHub handle `lena`; milestones are a
black flag circle. Timeline labels/times follow spec §16 exactly (demo now = 5 Nov 14:36).
- History: 05A Writing `JHK-0` · 05I Writing · Source `1CDY-0` · 05F Notes `1AVI-0` · 05G Papers `1BBA-0` ·
  05H Added & removed papers `1BYN-0` · 05K States `1DNS-0`
- Restore / milestone: 05B Restore — Writing `MOQ-0` · 05J Restore — Notes `1EBV-0` · 05L Restore — Papers
  `1ELF-0` · 05C Save Milestone `19KQ-0`
- Clock buttons: 03A `IN6-0` · 07A `JRC-0` · 01A `I3K-0` · 02A `IF2-0`
- Backup / export / onboarding: 10B `195H-0` · 06A `JPG-0` · 09A `K6A-0` · 11E `QWN-0` · 11F `QWO-0` ·
  00C `I0X-0` · 00K Back up this project `1F3R-0` · 00B `HUR-0` (no sharing)
- PDFs: 01J Library — PDFs not on this Mac `1FGY-0` · 02D Read — PDF not on this Mac `1FGZ-0` ·
  02E Read — Different PDF version `1FH0-0`
- Deleted: 00I, 05E.

## Slices
Worktrees `~/conductor/workspaces/thesis-app/04-<slice>`, branches `04/<slice>`. Wave 1 = backend, wave 2 = data + UI.

### Wave 1
**vcs-areas**: per-area commits and history.
- Owns: `crates/vcs/src/{area.rs (extend), commit.rs, history.rs, milestone.rs, trailers.rs, repo.rs, lib.rs}`,
  `app::services::vcs::policy` + `services/vcs/*` except restore/migrate, `crates/store` history migration (area
  column), `crates/typst-tools` summarize (+ Notes/Papers summarizers), `commands/history.rs` list/milestone parts.
- Spec §3, §4, §5, §11 (export hook = autosave all areas; "built from vN.k"; "Save as milestone"), §1.4.
- Tests: area map; every commit one area (scripted session); per-area policy with fake clock (60 s idle, 5 min
  max, close/switch/quit flush); progress-only commits hidden; labels `vN.k` per area; milestone numbering;
  milestone ≤ 150 ms, autosave ≤ 50 ms (report numbers).

**restore-migrate**: restore per area and migration.
- Owns: `crates/vcs/src/{restore.rs, migrate.rs}`, `tw_core::project` (`Manifest::restore_writing_from`,
  `library/collections.toml` move, `GITIGNORE` += `library/pdf/`, `[vcs] backup`), `app::services::vcs::restore*`,
  `commands/history.rs` restore parts, library loading of `library/collections.toml` (`crates/library`).
- Spec §1.2, §2, §7, §13.
- Tests: restore Writing leaves `notes/**`, `library/**` byte-identical, undo returns exact bytes; same for Notes
  (one/all) and Papers (one/all, `refs.bib` regenerated); `thesis.toml` keeps `id/kind/status/created/[vcs]`; PR #9
  project migrates (fixture) with nothing lost; `library/pdf/` untracked.

**backup-sync**: backup cadence and two-Mac merge.
- Owns: `crates/vcs/src/{remote.rs, sync.rs, sync/**, clone.rs}`, `app::services::{backup.rs, sync/**}`,
  `commands/sync.rs` (minus sharing commands, removed by `unshare`), `crates/github` except `sharing.rs`.
- Spec §1.5, §9 (push 2 min after last commit, after milestone, on quit, backoff 1/5/15 min, `BackupStatus`,
  structural TOML merge by id/field, milestone renumber before push, large-file exclusion, Open from GitHub keeps
  working, missing PDFs after clone).
- Tests: push to a local bare remote; debounce timing with fake clock; two clones writing vs annotating merge
  clean; same paper highlights both sides merge; same paragraph → conflict; offline milestone renumber.

**unshare**: remove sharing completely (spec §10).
- Owns: deletes `crates/github/src/sharing.rs`, `crates/github/tests/sharing.rs`, `crates/core/src/project/share.rs`,
  `fixtures/demo/shared.rs`, `ui/src/features/sync/{SharedWithMe*,LocalNotes*,Banners*}` (read-only banner),
  sharing commands/events/DTOs in `commands/sync.rs` + `lib.rs` registration, home "Shared with me" sidebar item,
  filter and cards, "shared with N" meta. Adds a store migration dropping the sharing tables (never edit
  `0006_sharing.sql`).
- Tests: build + all suites green; no `shar`/`collaborator` identifiers left (grep test in the report).

### Wave 2 (after design approval and wave 1 merged into lead)
**pdfs**: spec §8 + §1.3.
- Owns: `crates/library` attachments (`source_url`, `file_name`, missing state, re-anchor by text), import filling
  them, `app::services::{library*, reader*, import*}` download/choose, `ui/src/features/{library,reader}` badge,
  placeholder (02D), different-version notice (02E), "Download missing PDFs" (01J).
- Tests: missing PDF state; same-sha file accepted; different file re-anchors highlights by text, unplaced ones kept
  with "Not found in this PDF"; download from a local fake arXiv server.

**seed**: spec §16.
- Owns: `crates/tw-demo` / `fixtures/demo/**` history (milestones v19–v24 + area autosaves), one paper without PDF,
  `$TW_DEMO_DIR/remote.git`, "backed up 4 min ago".
- Tests: demo history every commit one area; v23→v24 Writing diff = 05A; labels match the artboards.

**history-ui**: Group A–C artboards.
- Owns: `ui/src/features/history/**`, clock buttons in Write/Notes/Library/Reader toolbars (only that button +
  `registerAction`), sidebar History badge, ⌘K entries "Save Milestone", "Compare with last milestone", "Restore…".
- Deep links: 05A, 05I, 05F, 05G, 05H, 05K-states as needed, 05B, 05J, 05L, 05C.
- Tests: vitest for timeline grouping/collapse, labels shown from DTO, restore sheet scope choice per area, milestone
  popover states, clock button navigates to the right tab.

**backup-ui**: Group D leftovers + E UI.
- Owns: `ui/src/features/sync/**` (minus deleted files), settings 10B pane, export sheet rows (06A/09A), onboarding
  11E/11F copy, New Project backup row (00C) + 00K sheet, sidebar footer backup glyph, ⌘K "Back up now".
- Deep links: 10B, 06A, 09A, 11E, 11F, 00C, 00K.
- Tests: status texts per `BackupStatus` state; backup switch; post-create sheet "Later" path.

## Waves
1. Contract (lead) → wave 1: `vcs-areas`, `restore-migrate`, `backup-sync`, `unshare` (parallel with design).
2. After owner approves the designs and wave 1 is merged: `pdfs`, `seed`, `history-ui`, `backup-ui`.
3. Lead review (§4 of the skill), full checks, snapshots of every deep link vs artboards.
