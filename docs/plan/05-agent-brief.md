# Issue 5: agent brief

Spec: `docs/plan/05-polish-performance-release.md` §1–§5 + §10 (scope revised 2026-11-23). Read `CLAUDE.md` and
`docs/plan/00-overview.md` (§7 tokens, §8 motion, §9 budgets) first. Lead branch: the orchestrator's current
branch (`git branch --show-current` in the lead worktree `~/conductor/workspaces/thesis-app/baghdad`; Conductor may
rename it). Icon, release and docs are Issue 7 (`07-release-open-source.md`, formerly 5b/5c), Windows is Issue 8: not here.

## Goal
Turn the feature-complete app into a product: every screen matches Paper (measured), every interaction feels
native, every budget in overview §9 is met and guarded by benches, the app is accessible and resilient, and all UI
strings go through `t()`. Also close the Issue 4 follow-ups.

## Owner decisions (2026-11-23)
- Full design check: `crates/screen-diff` + `scripts/screens.sh`, DSSIM score for **every artboard that has a deep
  link** (not only the original 36). Target ≤ 0.02 or a documented exception.
- Motion: no video (no Screen Recording permission). In-app **frame-timing probes** report dropped frames and jumps.
- All UI strings through a `t()` catalog now (English only).
- Accessibility: automated checks (axe-core + accessibility-tree dump per deep link). Owner does VoiceOver by hand.
- Reference machine for budgets = this Mac (M1 Pro, 16 GB).
- New Paper designs: crash banner, repair banner + "Locate…", Keyboard Shortcuts sheet, missing empty states +
  inline error rows (design agent audits which are missing). Approved artboards are listed under "Design".
- No Apple Developer ID; repo goes public (both only matter for 5b).

## Shared rules
- **Ownership**: edit only the paths your slice owns. Need a change elsewhere → note it in your report; the
  orchestrator routes it. Exception: one-line registrations (`specta_builder()` in `crates/app/src/lib.rs`, menu
  items, `registerScreen`, `registerAction`, mod lines). Add lines, never reorder or reformat others' lines.
- **Store migrations**: `resilience` may add `0010_*.sql`, `perf-core` may add `0011_*.sql`. Nobody else.
- **i18n contract** (built by `a11y-core`, wave 1): `ui/src/i18n/index.ts` exports `t(key, vars?)` with typed keys
  (`t("library.empty.title")`, `{name}` interpolation, plural helper `tn(key, count)`). Catalogs are per area:
  `ui/src/i18n/en/{common,shell,write,research,history}.ts`, merged in `index.ts`. Each slice owns its catalog file
  only (`common` + `shell` = `a11y-core` in wave 1, then `area-shell`). Typographic quotes and `·` exactly as in
  Paper. Lint rule (eslint `no-literal-string` style, added by `a11y-core`) is error in dirs already migrated.
- **Screen harness contract** (built by `harness`, wave 1): `scripts/screens.sh [codes…]` snapshots each deep link
  (fresh `TW_DEMO_DIR` per screen), exports the matching Paper "Window" frame, and writes
  `.context/screens/05/report.html` + `report.json` (code, score, pass, exception reason). `scripts/screens.sh
  --a11y [codes…]` also writes `a11y.json` per screen (axe violations + AX tree). Artboard ↔ code map:
  `scripts/screens/artboards.tsv` (code, title, artboard node id, Window node id); masks and exceptions:
  `scripts/screens/exceptions.toml`.
- **Screen ownership in wave 2**: a deep link belongs to the slice that owns the feature dir registering it.
- **Frame probe contract** (built by `bench`, wave 1): `--perf-script motion` runs the §2 interaction list and writes
  `.context/perf/motion.json` (per interaction: frames, dropped, max frame ms, jump count). Area slices rerun it for
  their interactions after fixes.
- **Demo data is seeded in the backend (`fixtures/demo` = `tw-demo`), never hard-coded in the UI.** Empty-state deep
  links need an empty world: each area slice adds its own seed file `fixtures/demo/states_<area>.rs`
  + one `mod` line in `fixtures/demo/seed.rs`.
- Motion only through `~/design/motion`; tokens only in CSS; no layout-property animation.
- Errors follow overview §6: inline, specific, actionable ("Couldn't reach Crossref · Retry"). Never a modal.
- Every behaviour gets a test (Rust or vitest). No `TODO`; later work = `// LATER(issue-5b): …` or
  `// LATER(windows): …`. Remove every `LATER(issue-5)` you meet in owned files.
- Commit after every step that compiles; push `05/<slice>`. Report numbers (ms, MB, fps, scores) in your report.
- Dev deps only for tooling: `image-compare` (MIT) for SSIM, **not** `dssim-core` (AGPL). `axe-core` as UI dev
  dependency, loaded only in dev/`--screen` builds.

## Design (Paper file "Thesis App", page "Full Design")
One design agent. Before drawing: write the full artboard list (code, title, artboard node id, "Window" child node
id) to `.context/05/design/artboards.tsv`; `harness` copies it to `scripts/screens/artboards.tsv`. Then these groups
in order, same calm native style as the existing screens (duplicate the closest artboard and change it):

### Group A: Recovery
1. **00L Projects — Crash banner**: on 00B, a quiet dismissible banner "Paper Writer quit unexpectedly · Show log".
2. **03L Write — Repair banner**: on 03A, `thesis.toml` could not be read; the app kept the last good copy. Banner
   copy plain ("Your project settings were damaged. Paper Writer restored the last good copy." · "Show details").
3. **00M Projects — Folder not found**: on 00B, a project card whose folder is missing ("Folder not found ·
   Locate…"); also the inline error for disk full / permission denied (one small frame).

### Group B: Keyboard Shortcuts
4. **12A Keyboard Shortcuts** sheet (Help › Keyboard Shortcuts, ⌘/): all shortcuts grouped (General, Navigation,
   Writing, Research, History), searchable, same sheet style as 00C/06A. Source of truth = the real keyboard map and
   `crates/app/src/menu.rs`; list them in the artboard.

### Group C: Empty states & inline errors (audit first)
5. Audit every area for missing empty states (spec §5: projects, library, reading in progress / queue empty, notes,
   highlights, citations "Type @ in the manuscript to cite a paper", history (05K exists), exports) and inline error
   rows (metadata lookup "Couldn't reach Crossref · Retry", "GitHub token expired · Reconnect", component download
   failure, offline). Draw what is missing as one "States" artboard per area with small frames side by side (like
   05K): **00S States — Projects & shell**, **01S States — Library & reading**, **07S States — Notes, highlights &
   citations**, **09S States — Write & export**. Style per overview §1.3 (13 px muted text + one primary action;
   dashed drop zone where dropping applies).

### Group D: Accessibility look
6. **A11Y Focus, zoom & contrast**: focus-visible rings on button, icon button, sidebar item, segmented control,
   text field, list row, card; 03A at UI zoom 130%; 03A sidebar + toolbar with `prefers-contrast: more` (hairlines
   `#00000033`, solid glass) and with reduced transparency. Must not change the default look.

**Approved by the owner 2026-11-24** (code · title · artboard / Window node id; PNGs in `.context/05/design/` of the
lead worktree; full map in `scripts/screens/artboards.tsv`):
- 00L Projects — Crash banner `1GMM-0` / `1GMN-0` · 03L Write — Repair banner `1GYK-0` / `1GYL-0` ·
  00M Projects — Folder not found `1GSL-0` / `1GSM-0`
- 12A Keyboard Shortcuts `1HB6-0` / `1HB7-0`
- 00S States — Projects & shell `1HSW-0` / `1HSX-0` · 01S States — Library & reading `1HXR-0` / `1HXS-0` ·
  07S States — Notes, highlights & citations `1I2M-0` / `1I2N-0` · 09S States — Write & export `1I7H-0` / `1I7I-0`
- A11Y Focus, zoom & contrast `1IT1-0` / `1IT2-0`

Owner answers (2026-11-24): Keyboard Shortcuts = **⇧⌘/** (⌘/ stays "comment line" in the editor); wording "GitHub
sign-in expired" (never "token"); "Show log" reveals the crash log file in Finder; "Show details" opens a small
sheet (same style as 00C) that says which file was damaged, that the last good copy was restored and where the
damaged copy was kept; Shortcuts search hides non-matching rows, no match → `No shortcut for “…”`.

## Slices
Worktrees `~/conductor/workspaces/thesis-app/05-<slice>`, branches `05/<slice>`.

### Wave 1 (parallel with the design agent)

**harness**: screen harness + automated a11y checks (spec §1.1).
- Owns: `crates/screen-diff/**` (new; bin `screen-diff`: SSIM via `image-compare`, DSSIM = 1/SSIM − 1, heatmap PNG,
  masks), `scripts/screens.sh`, `scripts/screens/**`, `ui/src/dev/a11y.ts` (axe run after `devScreenReady`, result
  via a dev command), `crates/app/src/snapshot.rs` (AX tree dump, a11y JSON), `ui/src/shell/{screens.ts,
  devScreens.ts}`, and adding **missing deep links** (one per artboard in `artboards.tsv`, with the design's states:
  01B drag-over, 03E error card, 05B sheet open, 11D frozen progress…) in the features' `screens.ts`/`index.ts`.
  Freeze caret blink and spinners in `--screen` mode.
- Paper export: `python3 .claude/skills/orchestrate-issue/scripts/paper.py get_screenshot '{"fileId":…,"nodeId":
  "<window>"}'` with `PAPER_OUT`; cache references in `.context/screens/05/paper/<code>.png`; scale both images to
  the same size. Paper not running → reuse cached refs and say so.
- Exceptions: Münster copy screens (11B, 11D, 11G, 00C, 00D, 04A) compared with text regions masked.
- Tests: screen-diff unit tests (identical = 0, known shift > 0, mask ignores region); a vitest that every code in
  `artboards.tsv` has a deep link. Report: first full `report.json` (score per screen) + a11y violation counts.

**perf-core**: Rust/startup performance + Issue 4 follow-ups (spec §3.2 Rust parts).
- Owns: `crates/app/src/{lib.rs (setup/bootstrap only), state.rs, commands/app.rs}`, `ui/src/shell/stores.ts`
  (bootstrap), `ui/src/main.tsx` startup, `crates/engine-host/**` (10-min background shutdown,
  transparent restart), LRU caps (`crates/pdf` tile cache, preview pages, `services/thumbnails.rs`), timers in
  `services/backup.rs` + `services/vcs/**` (idle wakeups only when changes exist), root `Cargo.toml` profiles,
  `.github/workflows/ci.yml`, `version_on_export` removal (`crates/core/{settings.rs,project/manifest.rs}`,
  `crates/vcs/src/migrate.rs`, onboarding uses → note for `area-shell` or remove the 2 UI uses in a separate
  commit), store migration `0011` if needed.
- Do: cached bootstrap snapshot (last project's sidebar counts, outline, first pages from disk) so first paint
  shows real content; defer manifest check, GitHub fetch, FTS warmup to after first paint / idle; startup `tracing`
  spans (process start → first paint → interactive); idle 0% CPU (60 s sample with `ps`/`powermetrics` if allowed);
  release profile (LTO, codegen-units 1, strip, panic) verified; `cargo bloat --release --crates` + `cargo udeps`
  report and fixes; app binary toward 9 MB; DMG ≤ 18 MB (CI fails on it since Issue 3); autosave ≤ 50 ms in release.
- Tests: bootstrap snapshot round-trip; engine shutdown/restart with a fake clock; LRU caps evict; no timer fires
  when idle (fake clock). Report: release first paint, launch → interactive, binary MB, DMG MB, autosave ms, idle CPU.

**bench**: measure + UI performance (spec §3.1, §3.2 webview parts, §3.2 memory).
- Owns: `crates/*/benches/**`, `bench/baselines/**` (critcmp JSON, committed), `.github/workflows/bench.yml`
  (macOS, nightly + PR label `perf`, fails on > 20 % regression), `crates/app/src/{probe.rs, cli.rs}` perf-script
  parts, new `crates/app/src/commands/perf.rs` (dev-only stats: memory app/webview/engine, IPC timings),
  `ui/src/dev/**` except `a11y.ts`, `ui/src/lib/perfMarks.ts`, `ui/vite.config.ts`, `ui/**/*.bench.ts`.
- Do: criterion benches (incremental compile, full compile, ⌘K search on 10k items, FTS rebuild 300 papers, tile
  render, diffmark of a chapter, milestone save) with baselines; vitest bench + `--perf-script` runs (library
  scroll 10k rows, ⌘K typing, editor keydown → paint, preview swap, **motion** = frame probe contract above,
  **soak** = open/close 50 papers, type 10 min (shortened flag for CI), switch projects 20×); Perf HUD ⌘⌥P (dev
  builds): fps, long tasks, IPC p50/p95, last compile ms, keystroke → preview ms, memory; route code-splitting
  (CodeMirror, reader, history own chunks), idle preload of the next chunk; UI bundle ≤ 1.2 MB gz.
- Leaks or slow paths found in feature code: don't fix them in feature dirs; list them (file, cause, repro) in the
  report for the wave-2 area slices. Known: Library `createRoot` leak since Issue 3.
- Tests: bench harness compiles in CI (`cargo bench --no-run`); perf-script parsers; HUD toggles. Report: all §9
  budget numbers measured vs budget, motion.json summary, soak memory growth.

**resilience**: crash, recovery, errors, offline (spec §5 minus empty states).
- Owns: `crates/app/src/logging.rs`, new `crates/app/src/crash.rs`, `crates/core/src/error.rs` (`AppError`
  messages), `tw_core::project` load/save paths (`.bak` of last good `thesis.toml` + paper toml, atomic writes,
  disk full / permission denied errors), DocumentStore journal replay tests, `scripts/kill-loop.sh`, new
  `ui/src/features/recovery/**` (crash banner, repair banner, Locate… flow), `window.onerror` hook (one line in
  `ui/src/main.tsx`, coordinate: perf-core owns the rest), offline retries in metadata lookup /
  component downloads (backend queues), store migration `0010` if needed.
- Do backend first; UI after the orchestrator sends "design approved" (artboards 00L, 03L, 00M).
- Do: panic hook + UI errors → crash report in `~/Library/Logs/Paper Writer/`, next launch banner; kill-loop
  (`kill -9` while typing, 50 iterations, zero data loss) as a script + a shorter cargo test; corrupt toml → `.bak`
  + repair banner; missing project folder → "Locate…"; audit every `AppError` call site: specific, actionable
  message + action kind (Retry, Reconnect, Locate, Show log) the UI can render.
- Tests: panic writes report; banner shows once; corrupt toml restored from `.bak`; atomic write leaves old file on
  failure (simulated ENOSPC/EACCES); kill-loop 50/50 (report result); offline queue retries.

**a11y-core**: shared accessibility, i18n, interaction basics (spec §2 shared parts, §4).
- Owns: `ui/src/{components/**, design/**, i18n/** (new), shell/** except screens.ts/devScreens.ts/stores.ts}`,
  `crates/app/src/menu.rs` (Help › Keyboard Shortcuts ⌘/, View › Zoom In/Out/Actual Size), `ui/eslint.config.*`.
- Do: `:focus-visible` rings on every component; roles/labels on components (list rows, tree, sheet titles
  announced, segmented = radiogroup); live regions for toasts + compile status (shell); contrast fixes in tokens
  (essential text ≥ 4.5:1, `--c-text-4` only for meta ≥ 11 px) without visibly changing the look;
  `prefers-reduced-motion`, `prefers-reduced-transparency`, `prefers-contrast: more`; UI zoom ⌘+/⌘− (90–130 %,
  persisted in settings, root font size); Tooltip hover intent (500 ms, then instant for 1 s); cursors (arrow on
  buttons, pointer on links, resize on split handles); scroll-edge fade utility (24 px mask) for glass pills and
  the batch bar; interruptible springs + velocity hand-off in shared components (Sheet, Popover, Segmented, split
  handle, Toast); i18n contract above + migrate components/shell strings; Keyboard Shortcuts sheet (after "design
  approved", artboard 12A) from one keyboard-map source.
- Tests: vitest per component (focus ring class, aria, zoom persists, hover intent timing with fake timers,
  reduced-motion skips springs); lint rule active for components/shell.

### Wave 2 (after design approval and wave 1 merged into lead)
Each area slice, for the deep links it owns: run `scripts/screens.sh <codes>` and fix every diff until ≤ 0.02 or
document the exception; fix axe violations; motion audit of its interactions (`--perf-script motion`, overview §8,
`/apple-design` rules: pointer-down feedback, interruptible, symmetric enter/exit, no layout animation); VoiceOver
labels/roles + logical focus order; migrate strings to its `t()` catalog (lint rule on for its dirs); empty states +
inline error rows from the approved States artboards (render `AppError` actions from `resilience`); fix the leaks
and slow paths `bench` listed for its dirs; truncation with 140-char titles and German compound words.

**area-shell**
- Owns: `ui/src/features/{launch,projects,templates,onboarding,settings (minus 10B pane),palette}/**`,
  `ui/src/shell/**` + `ui/src/components/**` + `ui/src/i18n/en/{common,shell}.ts` (handed over from a11y-core),
  `fixtures/demo/states_shell.rs`.
- Screens: 00A–00M, 00S, 10A*, 11*, 12A, A11Y. Interactions: sidebar navigation, segmented controls, sheet open/close,
  ⌘K open + typing, onboarding forward/back.

**area-write**
- Owns: `ui/src/features/{write,preview,frontmatter,folder,export,tables}/**`, `ui/src/i18n/en/write.ts`,
  `fixtures/demo/states_write.rs`.
- Screens: 03A, 03C, 03E, 03F, 03G, 03L, 04A*, 06A*, 09A, 09B, 09S + the write/preview/folder/export deep links.
  Interactions: preview update while typing, Folder pane (expand/collapse, context menu), preview window (open, zoom,
  cursor sync), Document Parts dragging across the main-text row, split handle.

**area-research**
- Owns: `ui/src/features/{library,reader,reading,notes,citations,research}/**`, `ui/src/i18n/en/research.ts`,
  `fixtures/demo/states_research.rs`.
- Screens: 01*, 02*, 03B, 03D, 03H–03K (whichever its features register), 07*, 08*, 01S, 07S. Interactions: library
  row insert (NEW), reading queue drag, reader zoom/pinch, 10k-row scroll. Known: Library `createRoot` leak.

**area-history**
- Owns: `ui/src/features/{history,sync}/**`, `ui/src/i18n/en/history.ts`, `fixtures/demo/states_history.rs`.
- Screens: 05*, 10B, 00J, 00K (sync-owned), history/sync deep links. Interactions: history change navigation,
  timeline selection, restore sheet. Also fix the two flaky tests (typst-engine inproc PDF `/ID`, UI PreviewPane
  click) at the root cause: `area-history` may edit those two test files only.

## Waves
1. Design agent (Paper) ∥ wave 1: `harness`, `perf-core`, `bench`, `resilience`, `a11y-core`. UI parts that need
   new artboards wait for "design approved".
2. After design approval and wave 1 merged: `area-shell`, `area-write`, `area-research`, `area-history`.
3. Orchestrator review (skill §4): full checks, `scripts/screens.sh` on every deep link, all budgets re-measured.
