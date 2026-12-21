# Issue 5b agent brief: Motion pass

Spec: `docs/plan/05b-motion-pass.md` (principles 1–10, catalogue rows A1–D6, code tasks, verification). Read it
fully; your rows are listed in your slice. Overview §8 (`00-overview.md`) holds the springs and fades. Where the
issue file and §8 disagree, the issue file wins. Lens: `/apple-design` (Designing Fluid Interfaces).

**No Paper in this issue.** Rest state must look exactly like today. Motion is reviewed by the owner in the
running app: the Motion Lab (`gallery-motion`, gate 2) and then the real screens (gate 3).

## Owner decisions (2026-12-03)
- Scope: **every catalogue row** A1–D6. Risky rows (A3 zoom-from-source, A10 stacked sheet) stay in; they can be
  dropped at gate 2 if they feel wrong in the Lab.
- Wave 1 = 3 parallel slices on stub contracts committed by the orchestrator (`prims-view`, `prims-list`, `lab`).
- Perf budgets: measure, fix clear misses, report remaining numbers. Not a hard gate.
- Rest-state check: snapshot every deep link before/after, side-by-side review + DSSIM as a hint (not strict 0.005).

## Shared rules
- **UI-only.** No Rust, no IPC, no migrations, no new dependencies (Motion is already installed).
- **Motion only through `~/design/motion`.** Never import `motion` directly. Springs/fades from §8 only; no new
  curves. Every primitive handles: reduced motion (150 ms opacity cross-fade, no slide/scale/zoom/stagger/FLIP),
  instant mode (`setInstantMotion(true)` in `--screen` deep links → end state at once), interrupt from the current
  presentation value, and `motionIdle()` tracking (go through the tracked `animate()` wrapper).
- **Never block input.** No `await` on an animation before a state change. New content is in the DOM and
  interactive from the first frame; leaving content gets `pointer-events: none` and fades on top.
- **Compositor only:** `transform`, `opacity` (`filter` only for materialize). The three allowed layout animations:
  #1 palette result list height (A11), #2 row height on insert/remove (B2/B3), #3 pane width via a CSS var (C2).
- **Rest state unchanged.** No colour, size, spacing or layout change at rest. If a motion needs a wrapper
  element, it must not change layout (`display: contents` is not animatable; use a wrapper with the same box).
- **Remove** CSS `transition:` on `transform`/size where a spring now owns the motion (keep colour/opacity
  transitions on tokens). `@keyframes` only for loops (spinner, sweep, shimmer) and the editor jump-to-line flash.
- **Ownership.** Edit only files your slice owns. Need a change elsewhere → smallest compiling change, list it
  in the report. The orchestrator resolves conflicts.
- **No hard-coded demo data in the UI.** Lab fixtures are local to the Lab file (dev only) and that is fine.
- **Tests.** Every primitive and every behaviour change gets a vitest. In vitest `matchMedia` is stubbed; use
  `setReducedMotionOverride(true)` and `setInstantMotion(true)` to test those modes. Use `tapMotion()` (below) to
  assert which properties a motion animated.
- Snapshots: fresh demo dir per screen:
  `TW_DEMO_DIR=$(mktemp -d) timeout 150 scripts/dev.sh --screen <code> --snapshot .context/screens/05b/<code>.png < /dev/null`.
  Check `lsof -ti tcp:$TW_DEV_PORT` first; kill a Vite from another worktree. Baselines from `main` (rest state)
  live in `<lead worktree>/.context/05b/baseline/<code>.png`: your snapshots must look the same.
- UI checks: `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`. Rust checks are not needed (no Rust
  changes), but `scripts/dev.sh` builds the app for snapshots.

## Seams (committed by the orchestrator on the lead branch before wave 1; stubs compile and are no-ops/fades)
`ui/src/design/motion.ts` became the folder `ui/src/design/motion/` (`index.ts` re-exports everything; imports of
`~/design/motion` are unchanged). Signatures are the contract: you may add options, never rename or remove.

| File | Exports | Owner (wave 1) |
|---|---|---|
| `core.ts` | everything that was in `motion.ts` + `setMotionTimeScale(n)`, `motionTimeScale()`, `tapMotion(fn)` | prims-view |
| `swap.tsx` | `<Swap key from? class?>{() => JSX}</Swap>`, type `Hint = { x?, y? }` | prims-view |
| `zoom.ts` | `zoomFrom(el, rect)`, `zoomTo(el, rect)`, `markZoomSource(el)`, `takeZoomSource()` | prims-view |
| `flip.ts` | `flip(container, mutate, opts?)` (items = `[data-flip-key]`) | prims-list |
| `rows.ts` | `insertRow(el, flash?)`, `removeRow(el)` | prims-list |
| `draw.ts` | `drawCheck(el)`, `paintIn(el, from?)` | prims-list |
| `components/lib/presence.ts` | `createPresence` (extend, keep API) | prims-view |
| `components/gallery/MotionLab.tsx` | Lab page (`gallery-motion` deep link, Gallery page `motion`) | lab |

- **A3 seam:** list/card code calls `markZoomSource(rowEl)` right before `router.navigate(...)`; the route outlet
  calls `takeZoomSource()` on the route change and zooms the new view from that rect. Back reverses into the
  same element if it is still connected and on screen, else falls back to A2.
- **A2 seam (wave 2, shell):** the router exposes the last navigation direction so `RouteOutlet` can pick the
  `from` hint. Shell owns it.
- **Slow motion:** `setMotionTimeScale(5)` multiplies every spring/fade duration in the `animate()` wrapper and the
  `--fade-fast`/`--fade-base` CSS tokens (set on `:root` at runtime). Dev only (`import.meta.env.DEV`); release
  ignores it.
- **Instant mode in the Lab:** `--screen gallery-motion` turns instant mode on at boot; the Lab turns it **off**
  on mount (and restores on cleanup), or nothing would move.

## Waves
1. **Wave 1** (parallel): `prims-view`, `prims-list`, `lab`. `lab` builds against the stubs and merges the two
   prims branches as they push (`git merge 05b/prims-view 05b/prims-list`) to try real motion.
2. **Gate 2:** orchestrator merges wave 1, starts `scripts/dev.sh --demo --screen gallery-motion` for the owner.
   Owner tunes values; orchestrator applies them (or resumes the owning worker). Values frozen.
3. **Wave 2** (parallel, from the merged lead): `shell`, `lists`, `research`, `write`, `verify`.
4. Orchestrator review, rest-state snapshot diff, perf numbers, §8 update, gate 3 in the app.

## Slices

### Wave 1

#### `prims-view`
- **Outcome:** view-level primitives real, interruptible, reduced-motion and instant-mode aware, tested.
- **Owns:** `ui/src/design/motion/{core.ts,swap.tsx,zoom.ts,index.ts}`, `ui/src/components/lib/presence.ts`,
  `ui/src/design/tokens.css` (only the `--fade-*` lines if slow-mo needs it), `ui/src/design/__tests__/{motion,reducedMotion}.test.ts`
  and new tests `ui/src/design/__tests__/{swap,zoom,timeScale,presence}.test.ts(x)`.
- **Rows (primitives for):** A1, A2, A3, A5, A10 (presence reverse path), C1, C3, C5, C9; slow motion; `tapMotion`.
- **Details:**
  - `<Swap>`: on key change, the previous children are kept in the DOM, positioned on top (absolute, same box),
    `pointer-events: none`, `aria-hidden`, fading out with `fade.fast`; the new children mount at once and enter
    with opacity 0→1 and the `from` hint (x/y px) → 0 on `spring.default`. A second key change mid-flight
    removes the oldest ghost and starts from current values. First render: no animation. Reduced: 150 ms
    opacity only. Instant: no ghost at all.
  - `zoomFrom(el, rect)`: el's own rect vs `rect` → start transform (scale ≈ max(rect/own, 0.96)... keep it calm:
    scale starts at 0.96, translate so the origin sits on the source rect's centre) + opacity 0→1, `spring.default`.
    `zoomTo` reverses. `markZoomSource`/`takeZoomSource`: a single slot holding the element and its rect,
    expires after 1 s or on take.
  - `createPresence`: keep API; make sure `reenter` continues from the current value (no re-mount, no jump) for
    open → close → open; add what route views, inspectors, panes, bottom bars and toolbar actions need (e.g. an
    `appear: false` option to skip the first enter). Document options in the header.
  - Time scale: `setMotionTimeScale(n)` (clamped 1–10, DEV only), applied in `animate()` (spring `duration` and
    tween `duration`/`delay` × n) and to `--fade-fast`/`--fade-base` on `document.documentElement`. Reset to 1 = token
    values restored.
  - `tapMotion(fn)`: dev/test hook called by `animate()` with `(el, keyframes, transition)`; `null` removes it.
- **Tests:** reduced = opacity only; instant = end state at once, no ghost; open→close→open never re-mounts and
  never jumps (opacity never resets to 0 mid-way); Swap input: new children clickable while old fades; time scale
  multiplies durations; zoom source expires.
- **Deep links to snapshot:** `01A`, `03A`, `07A` (must equal baseline).

#### `prims-list`
- **Outcome:** list primitives real and tested; Library's insert code moved into `insertRow`.
- **Owns:** `ui/src/design/motion/{flip.ts,rows.ts,draw.ts}`, new tests `ui/src/design/__tests__/{flip,rows,draw}.test.ts`,
  `ui/src/features/library/PaperList.tsx` (only the insert block: replace with `insertRow`).
- **Rows (primitives for):** B1, B2, B3, A12 (toast slide-up uses `flip`), C6 (`paintIn`), D3 (`drawCheck`).
- **Details:**
  - `flip(container, mutate, opts)`: measure `[data-flip-key]` items' rects (key = attribute value), run
    `await mutate()`, wait one frame for the DOM, measure again; items that stayed animate `x/y` from old delta to 0
    (`spring.default`); new items fade in (`fade.fast`); removed items: optional ghost fade-out (clone positioned
    absolutely at the old rect, `pointer-events: none`, `fade.fast`). Only items intersecting the container's
    viewport (± one viewport) animate. If more than `opts.maxAnimated` (default 40) visible items moved, cross-fade
    the container instead (opacity 0.4→1 on `fade.base`... pick a calm value, document it). Reduced/instant: just
    mutate. Must work with the virtualized lists (rows re-used by key; check `PaperList`'s virtualizer).
  - `insertRow(el, flash?)`: height 0 → natural (allowed layout animation #2) + opacity, `spring.default`; flash
    `--c-accent-soft` element opacity 1→0 over 1.2 s. Lift the existing code from `PaperList.tsx` and use it there.
  - `removeRow(el)`: opacity → 0 and height → 0 (`spring.default`); returns controls so callers (presence exit or
    ghost) can unmount after. Neighbours close the gap naturally because the height animates.
  - `drawCheck(svgEl)`: stroke-dash draw of a check path, 260 ms on the `fade.base` curve (`easeOut`).
  - `paintIn(el, from = "left")`: scaleX 0→1 with origin at `from`, 180 ms `easeOut`.
- **Tests:** flip moves only stayed items, threshold fallback at > 40, reduced/instant = no transforms;
  insertRow/removeRow end states; drawCheck/paintIn end states + reduced = opacity only.
- **Deep links to snapshot:** `01A`, `01K` (if it exists; else any Library screen) – must equal baseline.

#### `lab`
- **Outcome:** Motion Lab page where the owner can trigger every catalogue row on realistic mini-fixtures, with
  slow-motion ×5 and reduced-motion switches; slow-mo toggle also in the Perf HUD.
- **Owns:** `ui/src/components/gallery/MotionLab.tsx`, `MotionLab.module.css`, new `ui/src/components/gallery/motionLab/*`
  (fixture components), `ui/src/components/gallery/__tests__/MotionLab.test.tsx`, `ui/src/dev/PerfHud.tsx` (+ css)
  for the slow-mo switch. Registration (`gallery-motion` screen, Gallery page `motion`) is already committed.
- **Rows:** a section per catalogue group (A Shell, B Lists, C Panes, D Feedback) with one button (or one live
  fixture) per row A1–D6, labelled with the row code and plain words (from the catalogue). Fixtures: a mini window
  with a 3-item sidebar + toolbar title + content (A1/A2/A4/A5/A6/A7), a 20-row list with filter/sort/insert/remove/
  select-mode (B1–B6), card grid (B7), skeleton (B8), a drag-reorder list (B9), list + inspector (C1/C2), a 3-pane
  switcher (C3), focus toggle (C4), note card → expanded (C5), text with highlight paint-in (C6), timeline
  marker (C7), diagnostic card (C8), form ⇄ code (C9), press targets (D1), pin/star/copy (D2), check draw (D3),
  status dot (D4), progress bar (D5), onboarding dots (D6). Real components (`Popover`, `Sheet`, `toast`, `Tooltip`,
  `ToolbarGroup`, `SegmentedControl`, `ProgressBar`) are used where they exist so the Lab shows the real thing
  once wave 2 lands; rows whose motion lands only in wave 2 call the primitive directly on the fixture.
- **Details:** sticky header with **Slow motion ×5** and **Reduce motion** toggles (`setMotionTimeScale`,
  `setReducedMotionOverride`), plus "Replay all" is not needed. Lab turns instant mode off on mount. Lab must
  never block input: buttons can be mashed (interrupt tests). Uses tokens and existing components only; dev only.
  Merge `05b/prims-view` and `05b/prims-list` when they have pushed real primitives (check `git log origin/...`),
  rebuild, and make sure every row really moves.
- **Tests:** Lab renders all rows (A1–D6 labels present); toggles call the motion API; mounting turns instant
  mode off and unmount restores it.
- **Deep links:** `gallery-motion` (snapshot only as a smoke check that it renders; not a design target).

### Wave 2 (starts after gate 2; worktrees from the merged lead)

#### `shell`
- **Owns:** `ui/src/shell/*`, `ui/src/components/*` except `FilterSortButton.tsx`, `gallery/*` and `lib/presence.ts`
  (wave 1); `ui/src/features/{palette,launch,sync,recovery,settings}`.
- **Rows:** A1, A2 (router direction + `RouteOutlet` with `<Swap>`), A3 target side (outlet zooms from
  `takeZoomSource()`; Back reverses), A4 (toolbar title/subtitle cross-fade), A5, A6 (`ToolbarGroup` sliding segment),
  A7, A8 (audit every popover/menu/select), A9 (tooltip warm state), A10 (stacked sheet: parent scales 0.98 + dims),
  A11, A12 (toast stack FLIP + in-place cross-fade), A13, D1 audit of components (`Button`, `IconButton`, cards,
  `SidebarItem` highlight-only), D3 in the toast (check draws), D4, D5 (`ProgressBar`).

#### `lists`
- **Owns:** `ui/src/features/library/*` except `Inspector.tsx`; `ui/src/features/{reading,tables,projects,templates}`;
  `ui/src/components/FilterSortButton.tsx`.
- **Rows:** A3 source side (Library/Reading rows, project cards call `markZoomSource`), B1–B9 for 01A, 00G, 00H,
  00B, 00D, 01J, C2 for the Library inspector (list width var + inspector slide; Inspector content is `research`'s),
  D2 for list rows (star/pin in rows).

#### `research`
- **Owns:** `ui/src/features/library/Inspector.tsx`, `ui/src/features/{citations,notes,reader,research}`.
- **Rows:** C1 (Library + Citations inspector content cross-fade), C2 for Citations, C5, C6, D2 (pin, star,
  copy → copied), B1/B3/B4 for 07A, 08A, 08C, B6 for the Reader selection pill and find bar.

#### `write`
- **Owns:** `ui/src/features/{write,preview,frontmatter,history,export,onboarding,folder}`.
- **Rows:** C3, C4, C7, C8, C9, D3 (version saved, restore done, export done in sheets; sidebar History meta
  cross-fade is `shell`'s), D5 in export/progress views, D6, B9 front-matter reorder check.

#### `verify`
- **Owns:** `ui/src/dev/{perfScripts.ts,frameStats.ts}` (not `PerfHud.tsx`), new tests `ui/src/__tests__/motion-*.test.tsx`.
- **Outcome:** extend `perf-motion` with A1 (Library 312 rows → Notes), A3 (open paper), B1 (re-sort 312 rows),
  C3 (pane switch), C2 (inspector toggle); budgets from the issue reported per row in `.context/perf/motion.json`.
  A reduced-motion pass (`setReducedMotionOverride(true)` + `tapMotion`) walking A1, A3, B1, C2, C3 asserting only
  `opacity` animated; an input-not-blocked check (during A1 and C3, a click on the new view lands in the first
  frame). Run at the end against the merged lead (merge the other wave-2 branches as they push).
