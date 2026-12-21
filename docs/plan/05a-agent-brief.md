# Issue 5a agent brief: Consistency pass (redo)

Spec: `docs/plan/05a-consistency-pass.md` (rules 1–12, code tasks, glyph appendix). Paper file **"Thesis App"**
(file id `01M6KMWEXRH83MJCS6E719RBDK`), page **Consistency pass** (`p-C-0`). Design is done and approved
(owner, 2026-12-03). No design work in this issue. When the issue file and Paper disagree, Paper wins.

Reference PNGs of every artboard's **Window** child (1.6× = same size as app snapshots), exported by the
orchestrator: `<lead worktree>/.context/05a/design/<code>.png` (reference boards C1, C2, C3, C7, C8 are the whole
artboard at 1×). Node ids: `.context/05a/design/nodes.tsv` (`code<TAB>artboard id<TAB>Window id<TAB>name`).
Exact values: `python3 .claude/skills/orchestrate-issue/scripts/paper.py get_jsx
'{"fileId":"01M6KMWEXRH83MJCS6E719RBDK","nodeId":"<Window id>","includeNodeIds":false}'` (always pass
`fileId`), or `get_computed_styles`. Never read values from screenshots. Paper codes = app deep-link codes.

## Goal
One product look: one rounded mono icon set (C3), identical sidebar per kind with white-pill selection, icon-only
toolbar toggles, one filter & sort button, blue "+" create circles, every floating bottom bar 36 px on one line,
one UI font (no Geist Mono), one 30 px button shape, aligned edges. Behaviour changes only where the issue lists
them (Back/Forward visibility, filters into a menu, Reader stepper gone, Write status bar as pill).

## Owner decisions (2026-12-03)
- The first 5a run (branches `05a/{sidebar,chrome,fonts,buttons}`, hairline blue) is **not** reused. Build
  everything from `main` + this plan. Do not merge or cherry-pick those branches.
- Paper page "Consistency pass" is the approved spec for every screen. Boards C4, C5, C6 are superseded.
- 8 slices in 2 waves. Scope = the issue file as written; its non-goals stay untouched.

## Shared rules
- **UI-only.** No Rust, no IPC, no migrations. Filter/sort state stays in today's stores. Counts in menus come
  from store data, never hard-coded. If a deep link needs different demo data, it is seeded in the backend
  (`tw-demo`); report it first (unlikely to be needed).
- **Ownership.** Edit only files (or, where stated, lines) your slice owns. Need a change elsewhere → do the
  smallest compiling change and list it in the report. The orchestrator resolves merge conflicts.
- Tokens only in CSS (`var(--c-…)`). Add a token in `design/tokens.css` only if Paper's value has none; prefix
  per slice (`--ic-` icons, `--kit-` kit, `--sb-` sidebar2, `--ch-` chrome2) to avoid clashes. Wave 2 may reuse but
  not add tokens (add local CSS custom properties in the module instead).
- Motion only via `~/design/motion`. No new dependencies.
- Delete what a rule replaces (old SegmentedControl uses, filter rows, stepper, zoom chip, `navArrows`, Geist,
  `size34/36`, hairline/duotone glyphs once unused). Remove stale CSS header notes that cite old values.
- Snapshots: fresh demo dir per screen:
  `TW_DEMO_DIR=$(mktemp -d) timeout 150 scripts/dev.sh --screen <code> --snapshot .context/screens/05a/<code>.png < /dev/null`.
  Check `lsof -ti tcp:$TW_DEV_PORT` first; kill a Vite from another worktree. Read each PNG next to
  `<lead>/.context/05a/design/<code>.png` and fix differences that belong to your rules.
- Every behaviour change gets a vitest. UI checks: `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`.

## Seams (wave 1 produces, wave 2 consumes; wave 2 starts from the merged lead)
- `icons` → `~/design/icons`: every C3 glyph from the appendix as `createIcon` exports with a `filled?: boolean`
  prop (outline default). Default stroke 2, viewBox 24. Export names listed in a header comment of
  `design/icons/index.ts` (glyph → export name). Existing names keep working where the meaning is the same
  (re-pointed to the C3 path); renamed/removed ones are fixed at every call site by `icons`.
- `kit` → `~/components`:
  - `ToolbarGroup` icon-only toggle group: items `{ id, icon, label, shortcut?, on }`, renders 32×26 segments,
    `aria-label` + tooltip "Label ⌘X", `aria-pressed`; on = white segment + `filled` glyph. No text variant.
  - `FilterSortButton`: 30 px circle + `Popover` menu, props = sections (`Show` radio rows with counts, `Sort by`
    radio rows), value/onChange per section, `active` when a Show value ≠ the first ("All"). Exports a helper
    that formats the toolbar subtitle ("Unread · 34 of 128 papers · newest first").
  - `Button variant="create"` (30 × 30 blue "+" circle, needs `label` for tooltip/aria) and `IconButton`
    30 px circle with `on` state (+ 28 px small). Sizes 34/36 removed.
  - `components/BottomBar.module.css`: `.bar` (glass, 36 px, radius 18) + `.line` positioning helpers
    (`bottom: 12px` inside an inset pane; centred variant). Consumers compose it.
  - `shell/Toolbar` + `toolbarStore`: optional column layout so the list-side controls end at the list's right
    edge and the item actions end at the inspector's right edge (see rule 5). API is kit's choice; document
    it in `CLAUDE.md` "UI plumbing" with one example each for Library (list + inspector) and Notes (list pane +
    note).
  - Back/Forward in the shell toolbar iff `sidebarCollapsed()`; the `navArrows` flag is deleted.

## Design (approved, follow as is)
Paper page Consistency pass rows: 0 reference boards C1 C2 C3 C7 C8 · 1240 the five "after" screens 01A 07A 03A
02A 09A · 2480 Home 00A–00M, 00S · 3720 Library 01B–01J, 01S · 4960 Read + Write 02B–02E, 03B–03L · 6200 04A,
05A–05L · 7440 06A, 07B, 07S, 08A–08C, 09B, 09S · 8680 10A, 10B, 12A, A11Y · 9920 onboarding (unchanged).
No new artboards. Deep link 01K (new) = 01A with the filter & sort menu open, per board C8 (left).

## Slices

### Wave 1 (parallel, from the lead)

#### `icons` — rule 1 (port 1510)
- Outcome: the C3 rounded set is the only app-chrome icon set; every glyph has outline + filled forms.
- Owns: `ui/src/design/icons/*` (incl. `Icon.tsx`: `filled` prop), the icons block in
  `ui/src/components/gallery/Gallery.tsx`, icon tests. Call-site renames anywhere (import lines + JSX tag only).
- Do: appendix glyphs exactly (path data copied verbatim; cut-outs `stroke="white"` / `fill="white"`); default
  size per use stays with callers; delete hairline/duotone variants nothing imports (`rg` first). Glyphs not in
  the appendix (onboarding, citations status, history ops…) stay, but take stroke 2 + 24 viewBox only if the
  appendix has an equivalent.
- Mapping notes from the appendix: All Papers / All Notes / Templates own glyphs; Reader "Comment" = Notes pane
  glyph; Write right-pane "Paper" = Reading glyph.
- Artboards: C3, C7 (icon use), 01A, 03A.
- Deep links: 00B 01A 03A 02A (glyphs only).
- Tests: every appendix glyph exported; `filled` renders the on-paths (snapshot of `data-icon` + path count);
  no export renders `stroke-width` ≠ 2 by default for C3 glyphs.

#### `kit` — rules 3, 4, 5 (toolbar layout), 6, 7 (shared parts), 10 (shell toolbar) (port 1511)
- Outcome: the shared controls of the Seams section exist, are in the gallery, and Back/Forward follows the
  sidebar.
- Owns: `ui/src/components/{ToolbarGroup,FilterSortButton,Button,IconButton,NavArrows}.*`,
  `ui/src/components/BottomBar.module.css`, `ui/src/components/index.ts`, `ui/src/shell/{Toolbar,toolbarStore}.*`,
  the `navArrows:` lines in views (`CitationsView`, `ProjectsHome`, `LibraryView`, `HistoryView`,
  `TemplatesGallery`, `ManuscriptView`), every `size={34|36}` Button call site, kit blocks in
  `components/gallery/*`, `CLAUDE.md` UI plumbing lines, tests for these.
- Do NOT wire the new controls into feature views (wave 2 does). Existing `ToolbarGroup` users must still compile:
  migrate their props mechanically (keep behaviour), wave 2 restyles.
- Toolbar padding: right = left = content gutter (rule 12: project 20/20, home 28/28 `--content-pad-x`, pane
  toolbars 12/12; collapsed toolbar keeps left 14 for the sidebar button). Delete `.withArrows`.
- Icons: until `05a/icons` lands use whatever glyph exists; then `git merge 05a/icons` (orchestrator tells you
  via message, or check `git branch -a | grep 05a/icons` after your first commits) and switch to C3 glyphs
  (filter, add, select-mode, back/forward).
- Artboards: C1, C8, 01A, 01I (select on), 07A, 00B.
- Deep links: 00B 01A 07A (gallery: `--screen gallery` if registered, else the components gallery route).
- Tests: toggle group renders no text, has `aria-label`s and `aria-pressed`; FilterSortButton changes value,
  `active` follows a non-first Show value, subtitle helper output; `create` button has aria-label + tooltip;
  NavArrows rendered iff `sidebarCollapsed()`; ⌘[ still calls `router.back` with the sidebar open.

#### `sidebar2` — rule 2 (port 1512)
- Outcome: board C7 everywhere: identical project sidebar (only selection and Outline vs Collections differ),
  identical home sidebar, white-pill selection + filled icon, no blue/tint anywhere in the sidebar.
- Owns: `ui/src/shell/{Sidebar,projectNav}.*`, `ui/src/components/SidebarItem.*` (incl. its `--f-mono` lines),
  the titlebar sidebar toggle + search field + footer gear inside the sidebar, `ui/src/features/projects/ProjectSwitcher.*`
  tile only, sidebar tests, the sidebar block in `components/gallery`.
- Rules: Outline on Write routes (`manuscript`, `frontmatter`), Collections on every other project route and
  every overlay; overlays keep the underneath screen's selection; Manuscript meta has no ".typ"; History meta
  "v24" from data; outline current-chapter style; collections dots keep data colours.
- Depends on `icons`: start with layout/CSS; `git merge 05a/icons` once it exists, then switch glyphs + filled.
- Artboards: C7, 00B, 00G, 01A, 03A, 05A, 07A, 08A, 10A.
- Deep links: 00B 00G 01A 03A 05A 07A 08A 10A 00F.
- Tests: selected row renders the filled icon, white-pill class, no `#2F6BEB`/blue token in sidebar CSS;
  `contextualSection` outline on manuscript/frontmatter, collections elsewhere incl. overlays; home sidebar has
  Projects + Across projects groups; Manuscript row shows no ".typ".

#### `chrome2` — rules 6 (call sites: Cancel), 9 (Document Bar arrows), 11, 12 (port 1513)
- Outcome: no Geist Mono; Document Bar arrows only while the sidebar is collapsed; inspector/studio
  padding-inline 20; no bare-text Cancel/Later/Close.
- Owns: font lines everywhere (`font-family`, `font-variant-numeric`, `font-feature-settings`, mono-only
  `letter-spacing`) in every file `rg -l "f-mono|Geist" ui/` lists **except** `components/SidebarItem.module.css`;
  `design/{tokens,typography}.css` font parts, Geist `@font-face`s, `ui/public/fonts/GeistMono-*`, its
  `VERSIONS.txt` line; `features/write/DocumentBar.*`; padding lines in `features/library/Inspector.module.css`,
  `features/citations/*` studio pane, notes-list and settings-preview pane toolbars; `variant=` lines of
  Cancel/Later/Close buttons in sheets, popovers, footers (and removal of local CSS overrides that beat the shared
  Button size: grep `class={s.` on `<Button>`), Eyebrow/Kbd doc comments, `DeviceCodeSheet` digits → SF tabular.
- `--f-mono` → `var(--f-ui)` + `font-variant-numeric: tabular-nums` (eyebrows, versions, counts, dates, ⌘ hints,
  "Ln 24, Col 46", state labels, table headers, rail labels) or `var(--f-code)` for pasteable source (Typst
  editor, BibTeX, cite keys, code-style paths). Decide each site from that screen's Paper artboard; list doubtful
  ones in the report.
- Artboards: C2, 01A, 03B, 05A, 05B, 06A, 08A, 08B, 09S, 10A, 12A, 11E.
- Deep links: 01A 03B 03J 05A 05B 06A 08A 08B 10A 12A 11E.
- Tests: vitest guard that fails on `Geist` or `--f-mono` in `ui/src/**/*.{css,ts,tsx}`; Document Bar arrows iff
  collapsed; NewProjectSheet / ExportSheet Cancel renders the secondary class.

### Wave 2 (parallel, from the lead after wave 1 is merged)
Each slice uses the wave-1 seams as they landed (read `CLAUDE.md` UI plumbing + `design/icons/index.ts`).

#### `research` — Library, All Papers, Reading, Citations (port 1514)
- Owns: `ui/src/features/{library,reading,citations}/**`.
- Do: rules 3–7 for 01A–01J, 00G, 01D, 08A–08C: toolbar columns (search 240 ends at the table edge, actions at
  the inspector edge); `FilterSortButton` replaces All/Unread/Annotated/Cited segmented, the in-list Filter Row and
  the "N of M · sorted by" row (keep the Select-mode "N selected" line and the 01E scope chips); subtitle per
  rule 4; Add Paper = `create`; Select = icon button (on in Select mode, click again leaves it, no "Done");
  selection bar (01I, 08C) on the bottom-bar line (36 px, padding 0 4 0 14); Back/Forward in 01C/01F follows
  rule 10; new deep link `01K` (01A with the menu open, board C8 left).
- Artboards: 01A 01B 01C 01D 01E 01F 01H 01I 01J 00G 08A 08B 08C, C8.
- Deep links: 01A 01K 01C 01D 01E 01I 01J 00G 08A 08C.
- Tests: filter button changes the list + subtitle; on-state iff non-All; Select icon toggles mode; no
  SegmentedControl in LibraryView/CitationsView; 01K registered.

#### `notes` — Notes, All Notes (port 1515)
- Owns: `ui/src/features/notes/**`.
- Do: 07A, 07B, 00H, 07S: list-side toolbar `[title "46 notes"] [filter] [search 150]` ending at the list cards'
  edge; the search field + filters inside the list pane are removed; note side `[find-in-note when searching]
  [Pin · Link · More icon group] [+ New Note create]`; FilterSortButton (All Notes adds a Project section, its
  "All projects" select goes); format bar on the bottom line (note body `padding-bottom: 12px`); Write notes pane
  (03B/03J) and the Notes window keep working (03D layout is a non-goal).
- Artboards: 07A 07B 00H 07S 03B 03J.
- Deep links: 07A 07B 00H 03B 03J.
- Tests: filter changes list + subtitle; Pin "on" iff pinned; no search field inside the list pane.

#### `reader` — Reader + paper pane (port 1516)
- Owns: `ui/src/features/reader/**`.
- Do: rule 8: stepper removed (`OpenPapersStepper` deleted, menu anchors to the title chevron, ⌃⇥ still cycles);
  toolbar 52 px on every Reader screen; tools Select/Highlight/Comment/Draw = icon-only `ToolbarGroup`; Pager =
  bottom bar (‹ "4 / 19" › · divider · − "110%" +), toolbar zoom chip deleted (⌘+/⌘−/⌘0 keep working); 02B
  Highlights header (title + subtitle left, filter button right, hairline; colour/notes filter row removed,
  Show: All/Yellow/Green/Blue/Pink/With notes, Sort: By page/Newest); paper-note format bar docked 8 px;
  `PaperPane` pill (Write 03H/03K) = Reader pager layout on the bottom line; sidebar toggle 18 px C3 glyph.
- Artboards: 02A 02B 02C 02D 02E 03H 03K.
- Deep links: 02A 02B 02C 02D 02E 03H 03K.
- Tests: no stepper in the toolbar; zoom buttons in Pager change zoom; highlights filter changes rows +
  subtitle; tool group icon-only.

#### `write` — Write + preview (port 1517)
- Owns: `ui/src/features/{write,preview,folder,frontmatter}/**` (DocumentBar arrows already done by `chrome2`).
- Do: rule 9: subtitle "Chapter 3 · edited just now" (never a path); right pane Preview · Notes · Paper · Folder
  (exactly one on) + Focus = icon-only `ToolbarGroup`, "Export PDF" stays a text primary; StatusBar = floating
  pill (left 14, bottom 12, content width; errors keep red), code area bottom padding so the last line is never
  under it; preview `PagePill` on the bottom line (‹ dots "23 / 42" › · divider · − "100%" +). Screens behind
  overlays use the same Write layout (03C).
- Artboards: 03A 03B 03C 03E 03F 03G 03I 03J 03L 04A.
- Deep links: 03A 03B 03C 03E 03F 03G 03I 03J 03L 04A.
- Tests: toggle group icon-only with one of four on; subtitle has no ".typ"/"/"; StatusBar and PagePill share
  the bottom-line class; editor has bottom padding ≥ pill height + 12.

#### `home` — Projects home, Templates, History, Export, Settings, Shortcuts, palette, sync (port 1518)
- Owns: `ui/src/features/{projects,templates,history,export,settings,palette,sync,recovery,launch,onboarding}/**`,
  `ui/src/shell/KeyboardShortcutsSheet.*`.
- Do: 00B (+00C/00J/00L/00M) filter button sort-only (Recent/Due date/A–Z) + `create` New Project
  (`[title] [filter] [+]`, gap 8, padding 28/28; dashed "New Project" card keeps text); 00D Templates filter
  (Show: All/Theses/Papers, no create); History diff pill uses the shared bottom bar; 09A/09B/09S export, 10A/10B
  settings (list toolbar like Library behind the overlay is research's; settings panel itself here), 12A, 00E,
  00F, 00K, 05B–05L sheets match their artboards (button shapes, icons).
- Artboards: 00B 00C 00D 00E 00F 00J 00K 00L 00M 00S 05A–05L 06A 09A 09B 09S 10A 10B 12A.
- Deep links: 00B 00C 00D 00E 00F 00J 00K 05A 05B 05C 05F 06A 09A 09B 10A 10B 12A.
- Tests: projects sort menu changes order + subtitle; templates filter; history diff pill has the bottom-bar class.

## Waves
- Wave 1: `icons`, `kit`, `sidebar2`, `chrome2` (ports 1510–1513). `kit` and `sidebar2` merge `05a/icons` when it
  lands. Orchestrator merges each finished slice into the lead early.
- Wave 2: `research`, `notes`, `reader`, `write`, `home` (ports 1514–1518), branched from the lead after all of
  wave 1 is merged.
- Then orchestrator review + full checks + snapshots of every deep link in the issue's Verification list.
