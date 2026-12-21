# Issue 5: Polish, Performance & Release

> Read `00-overview.md` first. Requires Issues 1–4 merged.
> Goal: turn a feature-complete app into a product. Every screen matches Paper, every interaction feels Apple-native, every performance budget in overview §9 is met **and guarded in CI**, the app is accessible, resilient and shippable as a signed, notarized, auto-updating macOS app with the Liquid Glass icon. Windows is prepared (it compiles, gaps are documented) but not shipped.

> **Scope revised 2026-11-23 (owner):** Issue 5 = §1–§5 plus the Issue 4 follow-ups (brief:
> `05-agent-brief.md`). §6 icon, §7 release and §9 docs moved to **`07-release-open-source.md`** (formerly 5c). §8 Windows is
> **Issue 8** (`08-windows.md`), Linux Issue 9, both after the public macOS release (owner 2026-12-05). No Apple Developer ID (ad-hoc signed, "Open Anyway" steps in
> README); the source repo goes public, so one repo holds code and releases. 120 fps video capture is replaced by
> in-app frame-timing probes (no Screen Recording permission). VoiceOver: automated checks by agents; the owner
> listens manually at the end. Reference machine = the owner's M1 Pro 16 GB.

**Artboards in scope:** all 36 (final fidelity pass) · App Icon: Liquid Glass (packaging).

---

## 1. Design fidelity pass (all artboards)

### 1.1 Screen harness
- [ ] Make sure every artboard has a deterministic deep link: `paper-writer --demo --screen <code>` (e.g. `00B`, `01B` with a simulated drag-over state, `03E` with the error card open, `05B` with the sheet open, `11D` with frozen progress at the design's values). Fill the gaps left by Issues 1–4. Freeze time ("today" = seed date), disable caret blink and spinners (`--screen` mode renders them at the design's frame).
- [ ] `scripts/screens.sh`: launches each screen at window size 1520×930 (@2x), captures the window (`screencapture -l <id> -o`), exports the matching Paper artboard's **Window** frame via Paper MCP `export`/`get_screenshot` at the same scale, and computes a perceptual diff (`dssim-core` or `image-compare` crate in a small Rust tool `tools/screen-diff`). Writes `.context/screens/report.html` (side-by-side + heatmap + score per screen).
- [ ] Expected, documented exceptions: screens whose copy or title page intentionally differs because of the Münster template (overview §1.4: 11B, 11D, 11G, 00C, 00D, 04A). Compare those on layout only (mask the changed text regions).
- [ ] Target: DSSIM ≤ 0.02 per screen (text antialiasing differences tolerated). Anything above gets fixed or documented with a reason (e.g. real PDF content differs from mock).

### 1.2 Checklist per screen (agent fills a table in the PR)
Spacing (±1 px) · font family/size/weight/tracking · colors (exact hex) · radii · shadows/materials · icon paths and stroke widths · copy text (exact, including typographic quotes ’ “ ” and “·” separators) · states (hover, pressed, focus-visible, selected, disabled, Coming soon) · truncation and wrapping with long real-world titles (test with 140-char paper titles and German compound words).

---

## 2. Motion & interaction polish

- [ ] Audit every interaction against overview §8 and `/apple-design` (use the skill again for this pass): pointer-down feedback everywhere, interruptible springs (spam-click open/close sheets, popovers, segmented controls: no jumps), velocity hand-off on all drags (split handle, reading queue, Document Parts list incl. dragging across the main-text row, toasts), rubber-banding at limits, origin-aware popovers, symmetric enter/exit paths, no layout-property animation.
- [ ] Record 120 fps screen captures of: sidebar navigation, segmented controls, sheet open/close, ⌘K open + typing, onboarding forward/back, library row insert (NEW), reader zoom/pinch, preview update while typing, history change navigation, the Folder pane (expand/collapse, context menu), the preview window (open, zoom, cursor sync) and Document Parts dragging across the main-text row. Step through frame-by-frame; fix stutters, overshoots on non-momentum animations, and flashes. Save clips under `.context/motion/`.
- [ ] Hover intent: tooltips and hover cards wait 500 ms, then show instantly for adjacent items for 1 s (macOS behavior).
- [ ] Scroll: native momentum scrolling everywhere; scroll-edge fade under the glass page pills and the batch bar (mask gradient 24 px) instead of hard edges.
- [ ] Cursor feedback: `pointer` only on links; buttons keep the arrow (macOS convention); resize cursors on split handles.
- [ ] Sounds: none, except the system "Glass" sound on export done is **off** by default (setting). No haptics on Mac (Force Touch trackpad haptic on snap of split handle is optional; skip if fiddly).

---

## 3. Performance hardening

### 3.1 Measure
- [ ] Dev **Perf HUD** (⌘⌥P in dev builds): fps, long tasks, IPC round-trip p50/p95, last compile ms, keystroke → preview ms, memory (app/webview/engine).
- [ ] `cargo bench` suite with stored baselines (`criterion` + `critcmp`) for: incremental compile, full compile, search (⌘K) on 10k items, FTS rebuild (300 papers), tile render, diffmark of a chapter, version save. CI job `bench.yml` (macOS runner, nightly + on PR label `perf`) fails on > 20% regression.
- [ ] UI benchmarks (vitest bench + a scripted run in the real app via `--screen` + `--perf-script`): library scroll 10k rows (dropped frames), ⌘K typing latency, editor input latency (keydown → paint via `requestAnimationFrame` timing), preview swap latency.
- [ ] Startup trace: `tracing` spans from process start to first paint to interactive. Report in PR.

### 3.2 Fix until budgets (overview §9) are met
- [ ] Startup: `app_bootstrap` returns a cached snapshot (last project's sidebar counts, outline, first visible pages from disk cache) so the first paint shows real content. Defer: component manifest check, GitHub fetch, FTS warmup, update check (after 3 s idle).
- [ ] Webview: code-split routes (CodeMirror, reader, history each in their own chunk), preload the next likely chunk on idle, `content-visibility: auto` on long non-virtualized sections, avoid layout thrash (batch reads/writes), cap concurrent image decodes, `will-change` only during active animations.
- [ ] Rust: no blocking work on async threads (audit with `tokio-console` in dev), bounded channels, LRU caps (tiles 256 in RAM / 1 GB disk; preview pages 64; thumbnails 500), `mimalloc` in app too if it measurably helps, release profile verified (LTO/codegen-units/strip).
- [ ] Engine lifecycle: shut down the engine of a project that has been in the background for 10 min; restart transparently (warm start from on-disk font index).
- [ ] Idle: verify 0% CPU with the app idle for 60 s (Activity Monitor + `powermetrics` sample). No polling timers; timers coalesced (autosave/backup scheduler wakes only when changes exist).
- [ ] Memory: soak test (`--perf-script soak`: open/close 50 papers, type for 10 minutes, switch projects 20×). No growth > 10% after GC; fix leaks (event listeners, CM6 views, object URLs).
- [ ] Size: confirm DMG ≤ 18 MB, UI bundle ≤ 1.2 MB gz; remove unused deps (`cargo udeps`, `cargo bloat --release --crates` report attached to PR).

---

## 4. Accessibility & inclusivity
- [ ] VoiceOver: every control labeled; lists expose rows with meaningful names ("Retrieval-Grounded Generation…, 2020, read 100%, cited in chapters 2 and 3"); live regions for compile status and toasts; sheets announce titles; the PDF text layer and preview pages are readable (preview: Issue 2b's selectable text layer from engine `PageText` already holds the page text; make it reachable for VoiceOver). Include the Folder pane tree (`role=tree`), the preview window and the Document Parts list (drag alternatives ⌥↑/⌥↓ announced) in the walkthrough.
- [ ] Full keyboard operability: logical focus order, visible `:focus-visible` rings, no focus traps except modal sheets, shortcuts discoverable (Help › Keyboard Shortcuts sheet listing all, grouped).
- [ ] Contrast: essential text must meet 4.5:1. `--c-text-4 #8A8A8E` (≈ 3.4:1 on white) only for non-essential meta ≥ 11 px. Fix any violation without changing the look noticeably.
- [ ] `prefers-reduced-motion`, `prefers-reduced-transparency`, `prefers-contrast: more` (stronger hairlines `#00000033`, solid glass) all implemented and verified.
- [ ] Text size: support ⌘+ / ⌘− **UI zoom** (90–130%) persisted in settings (scales the root font size; layout uses rem where Issue 1 set it up).
- [ ] German UI strings are out of scope (English only), but all strings go through a `t()` catalog (`ui/src/i18n/en.ts`) so a German UI is a later add.

---

## 5. Resilience, errors, empty states
- [ ] Consistent error UI per overview §6: inline, specific, actionable (e.g. "Couldn't reach Crossref · Retry", "GitHub token expired · Reconnect"). Audit all `AppError` call sites.
- [ ] Panic hook (Rust) + `window.onerror` (UI) write crash reports to logs; next launch shows a dismissible banner "Paper Writer quit unexpectedly · Show log".
- [ ] Recovery: DocumentStore journal replay (Issue 2) tested by killing the app mid-typing (`kill -9`) in a loop (50 iterations, zero data loss). Corrupt `thesis.toml`/paper toml → keep `.bak` of last good, show repair banner. Missing project folder → "Locate…". Disk full / permission denied → clear messages, no partial writes.
- [ ] Empty states for: projects, library, reading (nothing in progress / queue empty), notes, highlights, citations (no citations yet: "Type @ in the manuscript to cite a paper"), history (only "Create thesis"), exports. Style per overview §1.3.
- [ ] Offline mode audit: the whole app works offline except metadata lookup, open-access PDFs, GitHub and component downloads, each degrading gracefully with queued retries.

---

## 6–9. Moved
§6 App icon (Liquid Glass dropped; redesign later), §7 Signing/updates/release and §9 Documentation: see
`07-release-open-source.md`. §8 Windows readiness: Issue 8 (`08-windows.md`; the Windows
clipboard marker is now `LATER(issue-8)`).

## 10. Acceptance criteria
- [ ] `scripts/screens.sh` report: every artboard with a deep link ≤ DSSIM 0.02 or a documented exception.
- [ ] All performance budgets in overview §9 met on the reference machine (M1 Pro 16 GB); numbers in the PR;
      `bench.yml` in place with baselines; frame-timing probes show no dropped frames / jumps on the §2 list.
- [ ] Automated accessibility checks pass on every deep link (axe-core + accessibility-tree dump); owner does the
      VoiceOver walkthrough by hand.
- [ ] Kill-loop test: 50/50 iterations without data loss.
- [ ] Every UI string goes through `t()`.
- [ ] No `LATER(issue-…)` markers remain for issues 1–5 (5b markers excepted).
