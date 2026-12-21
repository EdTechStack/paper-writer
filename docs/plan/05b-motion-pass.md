# Issue 5b: Motion pass (every change on screen moves like one calm, physical product)

> Read `00-overview.md` first (§8 Motion system). Requires Issue 5a (`05a-consistency-pass.md`) merged.
> Next: Issue 6 (`06-latex.md`). Icon/release/docs (formerly 5c) moved to Issue 7 (`07-release-open-source.md`) on 2026-12-05.
> Added 2026-12-03. Lens: the `/apple-design` skill (*Designing Fluid Interfaces*). Where this file and §8
> disagree, this file wins and §8 is updated in the same PR.

## Goal (plain words)
Today the app mostly **jumps**: you switch areas, filter a list, open a paper, pick another pane, and the
screen is replaced in one frame. Only a few pieces (sheets, popovers, toasts, the sidebar pill, onboarding)
move. After this issue:
- every change on screen has a short, quiet motion that explains **what changed and where it came from**;
- nothing ever waits for an animation: you can click, type or reverse at any moment;
- motion is calm and professional, not playful. No bounce unless your own drag threw something;
- at rest every screen looks **exactly** as it does now. This issue changes how things move, not how they look.

## How the owner reviews this (no Paper this time)
Paper only shows still frames, and the still frames do not change. So the design step is an **interactive
Motion Lab** in the running app instead of artboards ("an interactive demo is worth a million static designs").
1. **Gate 1, plan:** the owner reads the catalogue below (each row = one motion in plain words).
2. **Gate 2, Motion Lab:** wave 1 builds the motion primitives plus a dev page `gallery-motion` (deep link)
   where every motion in the catalogue can be triggered by a button, next to a **slow-motion ×5** switch and a
   **reduced-motion** switch. The owner runs `scripts/dev.sh --demo --screen gallery-motion`, tries them, and
   approves or adjusts (e.g. "route change too slow", "inspector should slide less"). Values are then frozen.
3. **Gate 3, app:** wave 2 rolls the approved motions out to every screen. The owner reviews in the real app.

## Principles (the rules every motion follows)
1. **Respond on press.** Every clickable thing reacts on pointer-down (buttons/cards scale 0.97–0.98 in 100 ms,
   rows/menu items highlight at once). Never only on release.
2. **Never block input.** New content is interactive from the first frame. Old content fades out *on top* while
   the new content is already there. No `await` on an animation before state changes.
3. **Interruptible, from where it is.** Every animation starts from the current on-screen value (Motion does
   this). Reversing mid-flight (open → close → open) never jumps or replays from the start.
4. **Same path in and out.** What slides in from the right leaves to the right. Popovers and zooms grow out of
   the thing you clicked and shrink back into it.
5. **Small distances, short times.** Content moves at most **12 px** (onboarding steps keep 40 px). Nothing
   takes longer than the springs in §8 (`snappy` .25, `default` .35, `sheet` .42). Opacity-only changes use
   `fade.fast` 120 ms / `fade.base` 200 ms.
6. **No bounce** except `spring.momentum` after a drag or flick that carried velocity.
7. **Hint the direction.** Back slides content slightly from the left, Forward from the right; a pane picked
   to the right of the current one comes from the right.
8. **Restraint.** No motion on things that change many times a second (typing, live preview text, scroll
   position, word counts while typing, progress percentages). No looping animation except real progress
   (spinner, indeterminate bar, skeleton shimmer). No stagger except the first appearance of card grids.
9. **Compositor only.** Animate `transform` and `opacity` (and `filter` for materialize). The only allowed
   layout animations are listed by name below (pane widths, row height on insert/remove) and are limited to
   one element at a time.
10. **Reduced motion.** With *Reduce motion* on, every motion becomes a 150 ms opacity cross-fade: no slide,
    no scale, no zoom, no stagger, no FLIP (items jump to place).

## Catalogue (what moves, and how)
Codes = deep-link screens where it shows. "Spring" names are from §8. Distances in CSS px.

### A. Shell
| # | Moment | Motion | Where |
|---|---|---|---|
| A1 | Switch area from the sidebar (Library → Notes) | Old view fades out (`fade.fast`) on top; new view fades in and rises y 4→0 (`default`). Toolbar title and subtitle cross-fade in sync. Sidebar pill already slides (keep). | all project + home screens |
| A2 | Back / Forward (⌘[ ⌘]) | As A1, but the new view comes from x −12 (Back) or +12 (Forward). | all |
| A3 | Drill in: open a paper from Library / Reading / All Papers, a project card from Home | **Zoom from source**: the new view starts at the clicked row/card's rectangle (scale ≈ 0.96, transform-origin at the row) and grows to full while fading in; old view fades. Back reverses into the same row if it is still on screen, else falls back to A2. | 01A→02A, 00B→03A, 01J |
| A4 | Toolbar title/subtitle changes in place (filter on, selection count, "34 of 128") | Text cross-fade `fade.fast`; width change of the title column is not animated. | 01A, 07A, 08A |
| A5 | Toolbar actions appear/disappear (Select mode, find-in-note) | Fade + scale 0.97→1 (`snappy`), from their own position; neighbours do not slide. | 01I, 07B |
| A6 | Icon toggle groups (`ToolbarGroup`, exclusive) | The white "on" segment **slides** to the new item like `SegmentedControl`'s thumb (`default`); glyph outline→filled cross-fades `fade.fast`. Non-exclusive toggles (Focus, Pin): fill fades in, glyph cross-fades. | 03B, 02A, 07A |
| A7 | Sidebar collapse / expand | Keep the current spring (Window.tsx); make sure the main column's left edge and the toolbar's Back/Forward follow on the same spring and frame. | all |
| A8 | Popovers, menus, Select, Filter & sort menu | Keep (grow from trigger, `snappy`). Check every popover uses `createPresence` so close reverses the open path; check-mark changes in menus fade, they do not jump. | C8, 00E |
| A9 | Tooltips | First tooltip after 600 ms hover; while one is open, neighbours show **at once** (warm state for 800 ms), macOS style. Fade only, no scale. | all |
| A10 | Sheets | Keep. **Stacked sheet** (a sheet opened from inside another sheet): parent scales to 0.98 and dims; returns on close. | 08B, 05B |
| A11 | ⌘K palette | Enters like a sheet from the top (y −8→0). **Result list height** follows the result count with `snappy` (allowed layout animation #1); rows cross-fade, never flicker on each keystroke (update at most once per frame). | 00F |
| A12 | Toasts | Keep enter/exit/swipe. When a toast leaves, the ones below **slide up into its place** (FLIP, `default`). In-place updates (export progress → done) cross-fade the text. | 09B |
| A13 | Launch overlay → first screen | Overlay fades out (`fade.base`) over the already-rendered screen; no second blank frame. | launch |

### B. Lists, tables, grids
| # | Moment | Motion | Where |
|---|---|---|---|
| B1 | Filter or sort change (Filter & sort menu, search typing paused, collection pick) | **FLIP**: rows that stay glide to their new place (`default`); rows that leave fade out (`fade.fast`); new rows fade in. Only rows in or near the viewport animate. If more than 40 visible rows change, cross-fade the whole list instead. | 01A, 00G, 07A, 00H, 08A, 00B, 00D, 02B |
| B2 | Insert (new paper, note, project, collection, version) | Keep and generalise Library's rule 7: row expands from height 0 (allowed layout animation #2) and flashes `--c-accent-soft`, fading over 1.2 s. | 01K, 07A, 00B |
| B3 | Remove (delete, archive, move to collection) | Row fades and collapses to 0 height (`default`); rows below close the gap. Undo re-inserts with B2. | 01A, 07A, 00B |
| B4 | Select mode on/off | Checkbox column slides in from x −8 with fade (`default`); row content shifts on the same spring. Bottom select bar (B6) enters together. | 01I, 08C |
| B5 | Row selection, hover | **No** motion on the selection highlight (macOS tables jump, that is correct): set on pointer-down. Hover fill uses `fade.fast`. | all lists |
| B6 | Floating bottom bars appear (select bar, Reader selection pill, find bar) | y 12→0 + fade (`default`), leave the same way. Content changes inside a bar cross-fade. | 01I, 02A, 03A |
| B7 | Card grids first appear (Projects home, Templates, All Notes cards) | Cards fade + rise y 6→0 with a **24 ms stagger, max 6 steps**; only on the first open of the view per session, never on Back. | 00B, 00D |
| B8 | Skeleton → content | Skeleton only if loading takes > 150 ms; content cross-fades in (`fade.base`) with no layout jump. Spinners only after 300 ms. | 05K-loading, 01S-rows |
| B9 | Reading queue / front-matter drag reorder | Keep (1:1 tracking, rubber band, momentum drop). Check neighbours make room with `default`. | 01J, 04A |

### C. Panes and inspectors
| # | Moment | Motion | Where |
|---|---|---|---|
| C1 | Inspector content changes (select another paper / citation) | Content cross-fades `fade.base`; no slide (the inspector is the same object, only its content changed). | 01A, 08A |
| C2 | Inspector shows / hides (Select mode, empty selection, window too narrow) | Inspector slides from x +16 with fade; list width follows on one spring via a CSS var (allowed layout animation #3, same pattern as `--editor-w` in ManuscriptView). Hide reverses. | 01A, 01I, 08A |
| C3 | Write right pane switch (Preview · Notes · Paper · Folder) | Old pane fades out, new pane fades in with x ±8 in the toggle's direction (left item = from left). Preview keeps its last decoded page during the fade (never a white frame). | 03A, 03B, 03H |
| C4 | Focus mode on/off | Right pane and sidebar slide out (x ±16 + fade, same spring); editor column re-centres on the same spring. Off reverses. | 03A |
| C5 | Notes: open a note from the list | Editor content cross-fades; the note list keeps its scroll. Expanded note (`ExpandedNote`) **zooms from its card** and back (A3 pattern). | 07A, 07B |
| C6 | Reader: margin notes, selection pill, highlight | New highlight paints in left → right (scaleX 0→1 from the selection start, 180 ms, `fade.base` curve); margin note grows from its highlight (origin at the highlight). Selection pill grows from the selection (keep). Zoom: pinch and ⌘± animate around the pointer / view centre with `snappy`, interruptible. | 02A, 02C |
| C7 | History: pick another version on the timeline | Timeline marker slides (`default`); compare stage cross-fades (`fade.base`). Area switch (Writing / Notes / Papers) uses `SegmentedControl` (keep) + content A1. | 05A, 05C |
| C8 | Diagnostic / quick-fix card in Write | Grows from its line marker (`snappy`), leaves the same way. | 03E |
| C9 | Document Settings Form ⇄ Typst | Cross-fade (`fade.base`); the field under the caret stays in place. | 04A |

### D. Feedback moments (completion, status)
| # | Moment | Motion | Where |
|---|---|---|---|
| D1 | Every button, icon button, card, sidebar row | Press: `bindPress` (scale 0.97, cards 0.98) everywhere; sidebar rows and menu rows highlight only (no scale). Audit: every clickable uses it. | all |
| D2 | Toggle-type icons (Pin, star, copy → copied) | Glyph swap with scale 0.85→1 (`snappy`) once, on the causal click only. | 07A, 08A |
| D3 | Export done, version saved (⌘S), restore done | Check mark **draws** (stroke 260 ms, `fade.base` curve) in the toast / sheet; sidebar History meta "v24 → v25" cross-fades with y 4→0. | 09B, 05B |
| D4 | Backup / sync status | Status dot colour cross-fades; spinner only while a real request runs. No idle pulsing. | 10B |
| D5 | Progress bars | Determinate value follows with `snappy` (never jumps back); done → fades out after 400 ms. | 06A, 09A |
| D6 | Onboarding | Keep step slides; progress dot width morph 6→18 (`default`) checked. | 11A–11G |

## Code tasks
### Wave 1: `motion-core` (then Gate 2)
- [ ] `~/design/motion`: keep the 4 springs + 2 fades. Add only what the catalogue needs, each with reduced-
      motion and instant-mode handling and `motionIdle` tracking:
  - `swap(container, key)` / `<Swap key>`: keyed cross-fade where old content stays on top while fading
    (A1–A2, C1, C3, C9), with optional `from: { x, y }` hint;
  - `zoomFrom(el, rect)` / `zoomTo(el, rect)`: A3/C5 zoom, origin from a captured `DOMRect`;
  - `flip(container, mutate)`: measure → mutate → animate deltas (B1, A12, B3 neighbours), viewport-limited,
    with the "> 40 rows → cross-fade" fallback;
  - `insertRow` / `removeRow`: lift Library's insert code out of `PaperList.tsx` (B2, B3);
  - `drawCheck(el)` (D3) and `paintIn(el)` (C6).
- [ ] Extend `components/lib/presence.ts` (`createPresence`) rather than adding a second presence helper; route
      views, inspectors, panes, bottom bars and toolbar actions all mount/unmount through it.
- [ ] Slow motion: a dev-only time scale in the `animate()` wrapper (multiplies spring/fade durations) and the
      `--fade-*` tokens; toggle in the Perf HUD (⌃⌥⌘P) and in the Motion Lab. Never shipped on in release.
- [ ] Motion Lab: gallery page `gallery-motion` (`registerScreen("gallery-motion", …)`), one button per
      catalogue row (realistic mini-fixtures: a 20-row list, an inspector, a 3-pane switcher, a toast stack,
      a toolbar group), plus slow-motion and reduced-motion switches. Not a deep-link snapshot target.
- [ ] vitest for every primitive: reduced motion = opacity only; instant mode = end state at once; interrupt
      (open → close → open) never re-mounts or jumps; `flip` fallback threshold.

### Wave 2: roll-out (after Gate 2; disjoint file ownership)
| Slice | Owns | Rows |
|---|---|---|
| `shell` | `shell/*`, `components/{Toolbar*,ToolbarGroup,Tooltip,Popover,Menu*,Select,Sheet,Toast}*`, palette | A1–A13, D1 audit of components |
| `lists` | `features/{library,tables,projects,templates,reading}` list/grid parts, `FilterSortButton` | B1–B9, D2 for list rows |
| `research` | `features/{library/Inspector,reader,notes,citations}` | C1, C2, C5, C6, D2 |
| `write` | `features/{write,preview,frontmatter,history,export,onboarding}` | C3, C4, C7, C8, C9, D3, D5, D6 |

- [ ] Remove CSS `transition:` on `transform`/size where a spring now owns the motion (keep colour/opacity
      transitions on tokens). `@keyframes` stay only for loops (spinner, sweep, shimmer) and the editor
      jump-to-line flash.
- [ ] Update §8 of `00-overview.md` with the new primitives and the three allowed layout animations.

## Verification
- **Rest state unchanged:** snapshot every existing deep link (instant mode) before and after; PNGs must be
  identical apart from known-flaky text antialiasing (DSSIM ≤ 0.005). This proves the issue changed no static
  layout.
- **Perf:** extend `perf-motion` with A1 (Library 312 rows → Notes), A3 (open paper), B1 (re-sort 312 rows),
  C3 (pane switch), C2 (inspector toggle). Budget at 120 Hz: 0 dropped frames for A1/A6/C1, ≤ 2 for A3/B1/C2/C3;
  no long task > 16 ms during any of them. `perf-typing` numbers unchanged (typing path untouched).
- **Input never blocked:** vitest/e2e: during A1 and C3, a click on the new view lands within the first frame.
- **Reduced motion:** with the override on, a test walks A1, A3, B1, C2, C3 and asserts only `opacity`
  animated.
- Rust + UI checks from `CLAUDE.md` pass.

## Acceptance criteria
- [ ] Owner approved the Motion Lab (Gate 2) and the result in the app (Gate 3).
- [ ] Every catalogue row is implemented, or listed in the PR with the owner's OK to drop it.
- [ ] No screen change happens in a single frame except the ones marked "no motion" (B5, typing, preview text).
- [ ] Every animation can be interrupted and reversed without a jump; none delays input.
- [ ] Reduced motion turns every motion into a ≤ 150 ms cross-fade.
- [ ] Rest-state snapshots unchanged; perf budgets above met.

## Non-goals
- Visual changes of any kind (colours, sizes, layout at rest). Those go to Paper first.
- Sound and haptics.
- New gestures (trackpad swipe Back/Forward, pinch on lists). Possible later issue.
- Liquid-Glass / materials changes; the app icon (redesign later, Issue 7 §1).
