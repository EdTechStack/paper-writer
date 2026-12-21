# Issue 5a: Consistency pass (sidebar, icons, toolbars, filters, bottom bars, type, buttons, edges)

> Read `00-overview.md` first. Requires Issue 5 merged; Issue 5b (`05b-motion-pass.md`) starts after this, then Issues 6–9 (icon/release/docs = Issue 7, `07-release-open-source.md`).
> **Redone 2026-12-03.** This replaces the first 5a plan (PR #14, hairline blue icons), which was never built.
> The owner reviewed the five "after" screens and chose a different direction: rounded monochrome icons,
> icon-only toolbars, one filter & sort button, and one bottom line for all floating bars.
> Spec: Paper file **"Thesis App"**, page **Consistency pass** (`p-C-0`). Every screen there is the target
> for the matching code on "Full Design" (same code, e.g. 01A, 03B, 05C). When this file and Paper disagree,
> Paper wins; pull exact values with `get_jsx` / `get_computed_styles`, never from screenshots.

## Goal
The app looks like one product:
- every screen has the same sidebar, built from one rounded, monochrome icon set;
- toolbars carry icons rather than text toggles, and filters and sorts sit behind one button;
- every floating bottom bar has the same height and sits on the same line;
- the app uses one UI font and one button shape, and every bar and pane lines up on the same edges.

Behaviour changes only where listed:
- Back/Forward visibility;
- filters and sorts move into a menu;
- the Reader paper stepper is removed;
- the Write status bar becomes a floating pill.

## Where things are in Paper (page Consistency pass)
| Row (y) | Screens |
|---|---|
| 0 | Reference boards: **C3 Icons · rounded set** (the icon set), **C7 Sidebar kit · rounded mono** (every sidebar state), **C8 Filter & sort menu** (Library + Notes), C1/C2 rules |
| 1240 | The five "after" screens that set the rules: **01A Library**, **07A Notes**, **03A Write**, **02A Read**, **09A Export** |
| 2480 | Home: 00A–00M, 00S |
| 3720 | Library family: 01B–01J, 01S |
| 4960 | Read + Write: 02B–02E, 03B–03L |
| 6200 | Document Settings 04A, History 05A–05L |
| 7440 | Export 06A, Notes 07B/07S, Citations 08A–08C, Export done 09B/09S |
| 8680 | Settings 10A/10B, Keyboard Shortcuts 12A, A11Y |
| 9920 | Onboarding 11A–11G, 11F′, 11P (unchanged by this issue) |

Boards C4, C5 and C6 are superseded (hairline / blue explorations). Do not implement them.

## Rules (what the code must do)

### 1. Icons: C3 rounded, monochrome
- One set: 24 viewBox, **stroke 2**, round caps and joins. Every glyph has an **outline** form (default) and a
  **filled** twin (selected / toggled on). Details inside a filled shape are cut out in white
  (`stroke="white"` or `fill="white"` in the appendix).
- Sizes: sidebar **17 px** in an 18 px slot, toolbar toggles **17 px**, filter/plus glyph 16 px, inline 14 px
  (search glyph in fields, sidebar search).
- **No colour on icons.** Idle sidebar icon `#6E6E73`; idle toolbar icon `#3A3A3C`; on/selected `#1D1D1F`.
  Blue only on the primary "+" button (white glyph on `#2F6BEB`).
- Path data for every glyph is in the appendix (copied from board C3). Replace the matching glyphs in
  `ui/src/design/icons/{nav,glyphs,notes,reader}.tsx`. Give the icon API a `filled` prop (or `*Filled`
  exports) so one name serves both states.
- Glyph meanings that changed: Library = three book spines (one tilted), Citations = closing quote marks,
  History = clock with counter-clockwise arrow, Export = tray with up arrow, Document Settings = two sliders,
  Notes = page with lines, Manuscript = pencil, Reading = open book, All Projects = house, Theses = mortarboard,
  Papers & Reports = page with folded corner, All Papers = two stacked pages, All Notes = two stacked note
  cards, Templates = page with a header band.

### 2. Sidebar (same on every screen; board C7)
- Structure is unchanged from Issue 5:
  - **Project screens:** Titlebar · project switcher · Search ⌘K · **Research** (Library, Reading, Notes) ·
    **Writing** (Manuscript, Document Settings, Citations) · **Project** (History, Export) · extra group ·
    spacer · footer (avatar, name, settings gear).
  - **Extra group:** **Outline** on Write routes (Manuscript, Document Settings); **Collections** everywhere
    else, including Settings, Shortcuts and palette overlays.
  - **Home screens:** Titlebar · Search all projects ⌘K · **Projects** (All Projects, Theses, Papers &
    Reports, Archive) · **Across projects** (All Papers, All Notes, Templates) · spacer · footer.
- Sidebar: 244 wide, bg `#F3F4F8`, radius 12, inset shadow `0 0 0 0.5px #0000000F`, padding 14 / 10 / 12,
  group gap 18.
- Rows: 28 px, radius 7, padding 0 8, gap 8, icon slot 18. Label SF 13 / 400 `#000`. The count / meta goes in
  a right-aligned 40 px slot: SF 11, `#8A8A8E`, tabular numbers.
  - Manuscript shows **no ".typ"** meta: files stay hidden.
  - History shows "v24".
- Section headers: SF 11 / 590, +0.06em, uppercase, `#8A8A8E`, padding 0 8 6.
- **Selected row** = white pill (`#FFFFFF`, shadow `0 0 0 0.5px #00000014, 0 1px 2px #0000000D`) and the
  **filled** icon in `#1D1D1F`. The label stays black at 400 weight. There is **no blue and no tint anywhere
  in the sidebar.**
- **Outline group:** chapter rows are 26 px, with the number in an 18 px slot (11 px `#8A8A8E`).
  - Done chapters show a green 12 px check.
  - The **current chapter** = bg `#0000000A` (no shadow), number `#1D1D1F`, label 13 / 590 `#000`, and the
    percentage 11 px `#6E6E73`.
  - Subsections are indented 34, 12 px `#6E6E73`.
- **Collections:** 26 px rows, 8 px colour dots (data colour, allowed), label `#3A3A3C`.
- Project switcher tile: 30×30, radius 8, gradient `#FFFFFF → #F1F2F5`, ring shadow, with the Theses glyph at
  16 px in `#3A3A3C`.
- Titlebar sidebar toggle = C3 "Sidebar" glyph (filled form), 18 px `#8A8A8E`. Search field 28 px, bg
  `#0000000B`, radius 8, 14 px search glyph `#8A8A8E`. Footer gear = C3 Settings outline glyph, 17 px
  `#6E6E73`, in a 28 px circle.
- An overlay (sheet, Settings window, Shortcuts, palette) keeps the selection of the screen underneath.

### 3. Toolbar toggles: icon-only
- A toggle group = container 30 h, padding 2, radius 15, bg `#0000000D`. Each segment is 32 × 26, radius 13,
  icon only.
  - **On** = white segment (shadow `0 0 0 0.5px #00000014, 0 1px 2px #00000014`) with the **filled** glyph
    in `#1D1D1F`.
  - **Off** = transparent segment with the outline glyph in `#3A3A3C`.
- **No text label inside a toggle** (03B used to show "Notes" next to the icon). The name lives in the tooltip
  and `aria-label`, with its shortcut.
- Applies to:
  - Write's right pane: Preview · Notes · Paper · Folder · Focus. Exactly one of Preview / Notes / Paper /
    Folder is on; Focus is a plain toggle.
  - Reader tools: Select · Highlight · Comment · Draw.
  - Notes actions: Pin · Link · More. Pin is "on" when the note is pinned.
- Text segmented controls stay **only** where they switch between views of the same thing: Paper / Highlights
  (Reader), Writing / Notes / Papers (History), Form / Typst (Document Settings), Rendered / Source (History
  stage), IEEE / APA (Citations studio).

### 4. Filter & sort: one button (board C8)
- One **30 px white circle** button: secondary shadow `0 0 0 0.5px #0000001F, 0 1px 2px #0000000F`.
  - Glyph `M4 7h16M7 12h10M10 17h4`, 16 px, stroke 2, `#1D1D1F`.
  - Tooltip "Filter & sort".
- It opens a menu (`Popover` + menu rows):
  - 240 wide, padding 6, radius 12, bg `#FCFCFDF2`, shadow `0 0 0 0.5px #0000001F, 0 12px 32px #1E285A29,
    0 2px 6px #0000000F`.
  - **Show** section: radio rows with counts; the current row gets a check and bg `#0000000A`.
  - Hairline divider.
  - **Sort by** section: radio rows with a check only.
  - Rows: 28 px, radius 7, padding 0 10, a 14 px check slot, label 13 `#000`, count 11 `#8A8A8E`. Section
    headers: 11 / 590 caps `#8A8A8E`.
- While a **Show** filter other than "All" is on:
  - the button is filled (`#1D1D1F`, glyph white);
  - the toolbar subtitle says what is shown, e.g. "Unread · 34 of 128 papers".
  - The sort choice appears at the end of the subtitle ("… · newest first").
- Replaces these controls (they are deleted, not moved):
  | Screen | Old control | Menu content |
  |---|---|---|
  | Library 01A–01J, All Papers 00G | All / Unread / Annotated / Cited segmented (toolbar or in-list "Filter Row"), "13 of 312 · sorted by…" row | Show: All papers, Unread, Annotated, Cited in my thesis · Sort: Newest first, Oldest first, Title A–Z, Recently opened |
  | Notes 07A/07B, All Notes 00H | All / On papers / Ideas / Supervisor segmented; All Notes' "All projects" select | Show: All notes, On papers, Ideas, Supervisor (All Notes adds a **Project** section) · Sort: Recently edited, Recently created, Title A–Z, By paper |
  | Citations 08A–08C | All / Cited / Uncited / Needs fix | Show: All, Cited, Uncited, Needs fix · Sort: Used in, Year, Key |
  | Projects home 00B (+00C/00J/00L/00M) | Recent / Due date / A–Z | Sort only: Recent, Due date, A–Z |
  | Templates 00D | All / Theses / Papers | Show: All, Theses, Papers |
  | Reader Highlights 02B | colour chips, "With notes", "By page" | Show: All, Yellow, Green, Blue, Pink, With notes · Sort: By page, Newest |
- Kept as is: Library search-results scope chips (01E: Title / Authors / Abstract / Highlights) and the
  "N selected" line in Select mode (01I, 08C).

### 5. Toolbar layout for list screens: edges follow the columns below
- The toolbar mirrors the body's columns. The **search field ends exactly at the right edge of the list or
  table it searches**; the actions for the selected item end at the inspector's right edge. Implement it as a
  toolbar grid with the same column widths as the body. Do not use magic gaps.
- **Library / All Papers / Settings backgrounds** (list 920 + inspector 340, both padding 20):
  - list side, `[title (grow)] [filter] [search 240]`, ending at the table edge (x = 900 in Main);
  - inspector side, `[Select] [+ Add Paper]`, ending at 1240.
- **Citations** (list 900 + studio 360): list side `[title] [filter] [search 240]`; studio side `[Select]`.
- **Notes / All Notes / Notes search** (list pane 356, padding 16):
  - list side `[title (subtitle shortened to "46 notes")] [filter] [search 150]`, ending at the list cards'
    right edge;
  - note side, right-aligned: `[find-in-note when searching] [Pin · Link · More group] [+ New Note]`.
  - The search field and filters that used to sit *inside* the list pane are removed.
- **Projects home / Templates:** `[title (grow)] [filter] [+ New Project]` (Templates: filter only), gap 8,
  padding 28 / 28.

### 6. Buttons
| Kind | Spec |
|---|---|
| Primary | 30 px high, radius 15, padding 0 14 (left 11 with icon), gap 6, SF 13 / 590, white text, bg `#2F6BEB`, shadow `#FFFFFF59 0 0.5px 0 inset, #2F6BEB59 0 1px 3px` |
| Secondary | same box, bg `#FFFFFF`, text `#1D1D1F` 13 / 510, shadow `#0000001F 0 0 0 0.5px, #0000000F 0 1px 2px` |
| **Create (icon)** | 30 × 30 circle, primary colours and shadow, white "+" glyph 16 px, stroke 2.2 |
| **Icon button** | 30 × 30 circle, secondary colours and shadow (filter, Select). "On" state = `#1D1D1F` fill, white glyph |
| Small icon button | 28 × 28 circle (pane headers: open-in-window, close) |
| Onboarding CTA | 40 px pill (unchanged, onboarding only) |
- **Create actions are icons:** Add Paper, New Note and New Project become the blue "+" circle. Their name and
  shortcut move into the tooltip and `aria-label` ("Add Paper ⌘N", …). The dashed "New Project" card on
  Projects home and the empty-state primaries (07S "New Note", 07S "Add Paper") keep their text.
- **Select** becomes an icon button with the check-in-circle glyph (appendix). In Select mode it is "on"
  (dark fill, white circle, dark check); clicking it again leaves Select mode, replacing the old "Done" text.
- Named actions keep text pills: Export PDF, Save Milestone…, Continue Writing, Open Paper, Edit Entry,
  Restore v23…, sheet buttons.
- **No bare-text Cancel.** Every Cancel / Later / Close is a Secondary button. This includes the 09S export
  footer and every sheet.
- Size changes carried over from the first plan (they were 36 px / radius 10 or 28/32 px): Import from Zotero /
  library, Edit Entry, Export sheet, Keyboard Shortcuts "Done", Restore (05B/05J/05L), Save Milestone popover,
  Sync conflict, GitHub access (00K), Open existing project (00J), Relink file (02D), inspector "Open Paper".

### 7. Bottom bars: one height, one line
- Every **floating bar at the bottom of a pane** is **36 px high**, radius 18, glass material:
  - bg `#FCFCFDD1`;
  - `backdrop-filter: blur(24px) saturate(180%)`;
  - shadow `#FFFFFFE6 0 0.5px 0 inset, #0000001F 0 0 0 0.5px, #1E285A29 0 10px 28px`.
- All of them share one line: the bar's **bottom edge is 20 px above the window bottom**. On project screens
  that is 12 px above the pane / card bottom, because Main is inset 8.
- Bars:
  | Bar | Where | Spec |
  |---|---|---|
  | **Write status** (was a 30 px strip with a top border) | Editor, `left: 14px`, `bottom: 12px`, width = content | dot + "Compiled in 38 ms" · "No errors" · 1 × 16 divider `#0000001A` · "3,412 words" · "Ln 24, Col 46"; padding 0 14, gap 12; errors keep their red state |
  | **Preview page pill** | Preview card, centred, bottom 12 | ‹ · page dots · "23 / 42" · › · divider · − "100%" + (padding 0 8, gap 12) |
  | **Paper pane pill** (Write 03H/03K) | same | same layout as the Reader pager |
  | **Reader pager** (was 34 px, page only) | Reading column, centred, bottom 20 | ‹ "4 / 19" › · divider · − "110%" +. **Zoom lives here**; delete the toolbar zoom chip (02B–02E) |
  | **Reader paper-note format bar** | Docked inside the paper-note card: `position:absolute; left/right/bottom: 8px` | B I H list check · @ cite [[ link |
  | **Notes format bar** (07A/07B/00H) | Note body `padding-bottom: 12px` | unchanged content |
  | **Library selection bar** (01I, 08C; was 44 / radius 14) | List, centred | padding 0 4 0 14 |
  | History diff pill (05A…) | already on the line | no change |
- Snapshot check: in 02A, 03A, 07A and 01I the vertical centres of all bottom bars on one screen are equal
  (±1 px).

### 8. Reader specifics
- **Remove the "1 of 3" open-papers stepper** from the Reader toolbar. You switch papers through the title's
  chevron menu (`OpenPapers.tsx` anchors under the title); ⌃⇥ still cycles.
- Reader toolbar is **52 px** on every Reader screen (some were 64). Left: traffic lights · sidebar toggle ·
  Back/Forward · title with chevron. Centre: Paper / Highlights. Right: tool group (icon-only).
- Highlights view (02B): header row = title + subtitle on the left, filter button on the right, hairline
  below. The colour / notes filter row is removed.

### 9. Write specifics
- Toolbar subtitle = "Chapter 3 · edited just now". **Never a file path** ("chapters/03-retrieval.typ …").
- Right-pane toggle group per rule 3; "Export PDF" stays a text primary.
- Document Bar: Back/Forward ("File History" ‹ ›) only while the sidebar is collapsed (rule 10). The 03J /
  03K / 03L designs no longer show them.
- Status bar = floating pill (rule 7). The editor needs `position: relative`; code must not be hidden under
  the pill: add bottom padding to the code area.
- Screens shown behind overlays (00F palette, 12A shortcuts, 06A export sheet, 00K backup sheet, 03C main
  window) use the same Write layout as 03A.

### 10. Back / Forward (unchanged from the first plan)
- Arrows show **only while the sidebar is collapsed** (right after the "Show sidebar" button). With the
  sidebar open the sidebar is the navigation. ⌘[ / ⌘] keep working in both states.
- Applies to the shell toolbar, Write's Document Bar, and the Library toolbars that still had them (01C, 01F).

### 11. Type (unchanged from the first plan)
- **Geist Mono is removed.** Everything that used it is SF Pro (`--f-ui`) with `font-variant-numeric:
  tabular-nums`:
  - section eyebrows, versions (v23, v24.1), counts, dates in timelines;
  - ⌘K / ⌘F hints, "Ln 24, Col 46", state labels;
  - table headers, settings rail labels.
- **JetBrains Mono** (`--f-code`) stays only for pasteable source: the Typst editor, BibTeX, cite keys
  (`@abernathy2020selecting`), file paths shown as code. **Libertinus Serif** stays for document content.
- Three fonts total, one job each: SF = the app, Libertinus = the document, JetBrains = source.

### 12. Edges (unchanged from the first plan)
- A toolbar's **right padding equals its left padding**, which equals the content gutter below it.
  - Project screens: 20 / 20.
  - Home screens: 28 / 28 (`--content-pad-x`).
  - Pane toolbars: 12 / 12.
- Inspector and Citations "Studio" pane: padding-inline **20**.

## Code tasks
- [ ] **Icons** in `ui/src/design/icons/{nav,glyphs,notes,reader}.tsx` + `Icon.tsx`:
  - C3 glyphs from the appendix, default stroke 2;
  - an outline/filled pair per glyph via a `filled` prop;
  - `currentColor` for the main stroke/fill and white for cut-outs.
  - Delete the hairline / duotone variants once nothing imports them (`rg` before deleting).
- [ ] **Sidebar** in `components/SidebarItem.{tsx,module.css}` + `shell/Sidebar.{tsx,module.css}`:
  - row spec and selected = white pill + filled icon (rule 2);
  - Outline current-chapter style;
  - meta slot (no ".typ");
  - project tile, titlebar toggle, search, gear glyphs.
  - Keep one sidebar definition per kind (project / home); Outline vs Collections is chosen by route.
- [ ] **Toggle groups** in `components/ToolbarGroup.{tsx,module.css}`:
  - icon-only segments (rule 3); remove the text-label variant;
  - use it in `features/write/ManuscriptView.tsx` (right pane), `features/reader/ReaderView.tsx` (tools) and
    `features/notes/NotesView.tsx` (pin/link/more).
- [ ] **Filter & sort**: new `components/FilterSortButton.{tsx,module.css}`, built on `Popover`:
  - sections with radio rows + counts; on/off state;
  - writes the subtitle text through the view's `useToolbar`.
  - Wire it into `LibraryView`, `NotesView` (+ All Notes), `CitationsView`, `ProjectsHome`,
    `TemplatesGallery`, `reader/HighlightsView`.
  - Delete the replaced `SegmentedControl` uses and the in-list "Filter Row" / "N of M · sorted by" rows
    (`library/PaperList.tsx`, `notes/NotesList.tsx`); keep the Select-mode count line.
  - Filter state stays where it is today (stores); only the control changes.
- [ ] **List toolbars**: `shell/Toolbar.{tsx,module.css}` gets an optional column layout (`columns: [list,
  inspector]`) so the search ends at the list edge and the actions at the inspector edge (rule 5).
  - Use it in Library, All Papers, Citations, Notes, All Notes.
  - Notes: move the search field out of the list pane into the toolbar.
- [ ] **Buttons** in `components/{Button,IconButton}.{tsx,module.css}`:
  - add the `create` (blue + circle) and 30 px icon-button variants with an `on` state.
  - Add Paper / New Note / New Project use `create` with a tooltip + `aria-label`; Select uses the icon button ("Select mode" glyph).
  - Carry over the first-plan size and Cancel fixes: one 30 px size for primary/secondary, remove
    `size34`/`size36`, sheet-footer Cancel/Later/Close `variant="secondary"`.
- [ ] **Bottom bars**: one `components/BottomBar.module.css` (glass, 36 px, radius 18, bottom line) used by:
  - `write/StatusBar` (now a floating pill), `preview/PagePill`, `reader/Pager` (+ zoom controls moved from
    the toolbar);
  - `reader/PaperPane` pill, the `reader/PaperNotePanel` format bar (docked 8 px), `notes/FormatBar`;
  - the `library/LibraryView` selection bar, and the History diff pill.
  - Add code-area bottom padding so the last line is never under the status pill.
- [ ] **Reader**:
  - remove the stepper from the toolbar; `OpenPapers.tsx` menu anchors to the title chevron;
  - toolbar height 52; move zoom into `Pager`.
- [ ] **Write**: subtitle "Chapter N · edited …" (no path); Document Bar arrows follow rule 10.
- [ ] **Back/Forward**, **Fonts**, **Edges**: as in the first plan.
  - Show arrows iff `sidebarCollapsed()`; delete the per-view `navArrows` flag and `.withArrows`.
  - Drop `--f-mono` + the Geist `@font-face`s and woff2s; convert the ~59 `var(--f-mono)` uses to
    `--f-ui` + tabular-nums or `--f-code`.
  - Toolbar padding right = left; inspector/studio padding-inline 20.
- [ ] **Deep links**: add `registerScreen("01K", …)` = 01A with the filter & sort menu open (board C8). Make
  sure 01I, 08C, 02B–02E and 03B–03L still render with the new controls.
- [ ] **Gallery** in `components/gallery`: add samples for the icon set (outline/filled), sidebar states,
  toggle group, filter button + menu, create/icon buttons and the bottom-bar pill.
- [ ] Remove stale design notes in CSS headers that cite old values (hairline, blue selection, 44 px
  selection bar, …).

## Verification
- Snapshot with `scripts/snap.sh` and compare each against its Consistency-pass copy in Paper (screenshot the
  artboard's "Window" child): 00B 00D 00G 00H 01A 01K 01I 01J 02A 02B 02C 03A 03B 03H 04A 05A 07A 07B 08A
  08C 09A 10A 12A.
- vitest:
  - sidebar selected row renders the filled icon and no blue;
  - Outline on Write routes, Collections elsewhere;
  - Back/Forward rendered iff the sidebar is collapsed (toolbar + Document Bar);
  - `FilterSortButton` changes the list filter and the subtitle, and its "on" state follows a non-All filter;
  - the toggle group renders no text and has `aria-label`s;
  - the Reader toolbar has no stepper;
  - Write status bar and page pill share one bottom line (class/position check).
- `rg "Geist|--f-mono" ui/` returns nothing; `rg "#2F6BEB" ui/src/shell/Sidebar* ui/src/components/SidebarItem*`
  returns nothing.
- Rust + UI checks from `CLAUDE.md` pass.

## Acceptance criteria
- [ ] Every project screen shows the identical sidebar; only the selected row and Outline vs Collections
      differ. Home screens share their own identical sidebar. Selection = white pill + filled black icon.
- [ ] All sidebar, toolbar and shell icons are the C3 rounded set; no icon in app chrome is coloured.
- [ ] Toolbar toggles are icon-only; "on" = white segment + filled icon.
- [ ] Library, All Papers, Notes, All Notes, Citations, Projects home, Templates and Highlights have one filter
      & sort button instead of segmented filters, and its menu matches board C8.
- [ ] On list screens the search field ends at the list's right edge and the item actions end at the
      inspector's right edge.
- [ ] Add Paper, New Note and New Project are blue "+" circles with tooltips; Select is an icon button.
- [ ] Every floating bottom bar is 36 px and sits on one line, 20 px above the window bottom. The Write
      status bar is a pill; the Reader pager carries zoom.
- [ ] The Reader has no "1 of 3" stepper; papers switch from the title menu.
- [ ] No Geist Mono; mono only for source text. One 30 px button shape; no bare-text Cancel.
- [ ] Snapshots match the Consistency-pass page.

## Non-goals (leave as is)
- **Empty-state illustration tiles** on the states boards (00S, 01S, 07S, 09S): their glyphs are still
  blue-tinted in Paper. Owner has not decided; keep the current look.
- The A11Y board's scaled sidebar specimens; the Notes window (03D) layout; the onboarding layout.
- History's view switches and the stage bar (already consistent); Document Settings layout.
- Data colours (collection dots, highlight colours, status dots, Ch chips) stay coloured.
- Inner side margins of sheets (40 px on older sheets vs 32 px on newer ones).

## Appendix A: C3 rounded glyphs (copied from board C3)
24 viewBox, `fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"`
on every element unless the element says otherwise. `fill="currentColor"` = filled with the icon colour;
`stroke="white"` / `fill="white"` = cut-out. "off" = outline (default), "on" = selected / toggled.

```
All Projects
  off: <path d="M4 10.6c0-.6.3-1.2.8-1.6l6-4.7a2 2 0 0 1 2.4 0l6 4.7c.5.4.8 1 .8 1.6V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/><path d="M9.5 15c1.5 1.2 3.5 1.2 5 0"/>
  on:  <path d="M4 10.6c0-.6.3-1.2.8-1.6l6-4.7a2 2 0 0 1 2.4 0l6 4.7c.5.4.8 1 .8 1.6V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" fill="currentColor"/><path d="M9.5 15c1.5 1.2 3.5 1.2 5 0" stroke="white"/>
Theses
  off: <path d="M2.5 9.5L12 5l9.5 4.5L12 14z"/><path d="M6.5 11.8V16c0 1.5 2.5 3 5.5 3s5.5-1.5 5.5-3v-4.2"/><path d="M21.5 9.5V14"/>
  on:  <path d="M6.5 11.8V16c0 1.5 2.5 3 5.5 3s5.5-1.5 5.5-3v-4.2L12 14.4z" fill="currentColor"/><path d="M2.5 9.5L12 5l9.5 4.5L12 14z" fill="currentColor"/><path d="M6.8 12.6L12 15.1l5.2-2.5" stroke="white" stroke-width="1.6"/><path d="M21.5 9.5V14"/>
Papers & Reports
  off: <path d="M7 3h6.5L19 8.5V19a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M13 3.5v4a1.5 1.5 0 0 0 1.5 1.5h4"/><path d="M9 13h6M9 16.5h4"/>
  on:  <path d="M7 3h6.5L19 8.5V19a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" fill="currentColor"/><path d="M13 3.5v4a1.5 1.5 0 0 0 1.5 1.5h4" stroke="white" stroke-width="1.6"/><path d="M9 13h6M9 16.5h4" stroke="white"/>
Archive
  off: <rect x="3" y="4" width="18" height="5" rx="2"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9"/><path d="M10 13h4"/>
  on:  <rect x="3" y="4" width="18" height="5" rx="2" fill="currentColor"/><path d="M5 11.5h14V18a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z" fill="currentColor"/><path d="M10 15h4" stroke="white"/>
All Papers
  off: <path d="M16 6.5V5a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h1.5"/><rect x="8" y="7" width="12" height="14" rx="2.5"/><path d="M11.5 12h5M11.5 15.5h3"/>
  on:  <path d="M16 6.5V5a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h1.5"/><rect x="8" y="7" width="12" height="14" rx="2.5" fill="currentColor"/><path d="M11.5 12h5M11.5 15.5h3" stroke="white"/>
All Notes
  off: <path d="M7 7V5.5A2.5 2.5 0 0 1 9.5 3h9A2.5 2.5 0 0 1 21 5.5v9a2.5 2.5 0 0 1-2.5 2.5H17"/><rect x="3" y="7" width="14" height="14" rx="2.5"/><path d="M7 12h6M7 15.5h4"/>
  on:  <path d="M7 7V5.5A2.5 2.5 0 0 1 9.5 3h9A2.5 2.5 0 0 1 21 5.5v9a2.5 2.5 0 0 1-2.5 2.5H17"/><rect x="3" y="7" width="14" height="14" rx="2.5" fill="currentColor"/><path d="M7 12h6M7 15.5h4" stroke="white"/>
Templates
  off: <rect x="4" y="3" width="16" height="18" rx="3"/><path d="M4 9h16M10 9v12"/>
  on:  <rect x="4" y="3" width="16" height="18" rx="3" fill="currentColor"/><path d="M5 9.5h14M10.5 10v10" stroke="white" stroke-width="1.6"/>
Library
  off: <rect x="3.5" y="4" width="4.5" height="16" rx="1.5"/><rect x="9.5" y="4" width="4.5" height="16" rx="1.5"/><rect x="15.5" y="4.5" width="4.5" height="15.5" rx="1.5" transform="rotate(-12 17.75 12.25)"/>
  on:  <rect x="3.5" y="4" width="4.5" height="16" rx="1.5" fill="currentColor"/><rect x="9.5" y="4" width="4.5" height="16" rx="1.5" fill="currentColor"/><rect x="15.5" y="4.5" width="4.5" height="15.5" rx="1.5" transform="rotate(-12 17.75 12.25)" fill="currentColor"/><path d="M5.75 8v1.5M11.75 8v1.5" stroke="white" stroke-width="1.6"/>
Reading
  off: <path d="M12 7c-1.8-1.6-4.5-2.2-8-2v13c3.5-.2 6.2.4 8 2 1.8-1.6 4.5-2.2 8-2V5c-3.5-.2-6.2.4-8 2z"/><path d="M12 7v13"/>
  on:  <path d="M12 7c-1.8-1.6-4.5-2.2-8-2v13c3.5-.2 6.2.4 8 2 1.8-1.6 4.5-2.2 8-2V5c-3.5-.2-6.2.4-8 2z" fill="currentColor"/><path d="M12 8v10.5" stroke="white" stroke-width="1.6"/>
Notes
  off: <rect x="4" y="3" width="16" height="18" rx="3"/><path d="M8 8h8M8 12h8M8 16h5"/>
  on:  <rect x="4" y="3" width="16" height="18" rx="3" fill="currentColor"/><path d="M8 8h8M8 12h8M8 16h5" stroke="white"/>
Manuscript
  off: <path d="M15.5 4.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4z"/><path d="M13.5 6.5l3 3"/>
  on:  <path d="M15.5 4.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4z" fill="currentColor"/><path d="M13.5 6.5l3 3" stroke="white" stroke-width="1.6"/>
Document Settings
  off: <path d="M4 7h8.5M17.5 7H20M4 17h2.5M11.5 17H20"/><circle cx="15" cy="7" r="2.5"/><circle cx="9" cy="17" r="2.5"/>
  on:  <path d="M4 7h8.5M17.5 7H20M4 17h2.5M11.5 17H20"/><circle cx="15" cy="7" r="2.8" fill="currentColor"/><circle cx="9" cy="17" r="2.8" fill="currentColor"/>
Citations
  off: <path d="M10 11H6.5A1.5 1.5 0 0 1 5 9.5v-2A1.5 1.5 0 0 1 6.5 6h2A1.5 1.5 0 0 1 10 7.5V12c0 3-1.5 5-4 6"/><path d="M19 11h-3.5A1.5 1.5 0 0 1 14 9.5v-2A1.5 1.5 0 0 1 15.5 6h2A1.5 1.5 0 0 1 19 7.5V12c0 3-1.5 5-4 6"/>
  on:  <rect x="5" y="6" width="5" height="5.5" rx="1.5" fill="currentColor"/><rect x="14" y="6" width="5" height="5.5" rx="1.5" fill="currentColor"/><path d="M10 10v2c0 3-1.5 5-4 6M19 10v2c0 3-1.5 5-4 6"/>
History
  off: <path d="M3.5 12a8.5 8.5 0 1 0 2.5-6"/><path d="M3.5 4.5v4h4"/><path d="M12 8v4.5l3 2"/>
  on:  <path d="M3.5 12a8.5 8.5 0 1 0 2.5-6" fill="currentColor"/><path d="M3.5 4.5v4h4"/><path d="M12 8v4.5l3 2" stroke="white"/>
Export
  off: <path d="M12 14V4M8 7.5l4-4 4 4"/><path d="M5 11.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-6.5"/>
  on:  <path d="M5 11.5h3.5v1a3.5 3.5 0 0 0 7 0v-1H19V18a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z" fill="currentColor"/><path d="M12 12.5V4M8 7.5l4-4 4 4"/>
Settings
  off: <path d="M12 3l1.9 1.8 2.6-.4.9 2.5 2.5.9-.4 2.6L21 12l-1.5 1.6.4 2.6-2.5.9-.9 2.5-2.6-.4L12 21l-1.9-1.8-2.6.4-.9-2.5-2.5-.9.4-2.6L3 12l1.5-1.6-.4-2.6 2.5-.9.9-2.5 2.6.4z"/><circle cx="12" cy="12" r="3"/>
  on:  <path d="M12 3l1.9 1.8 2.6-.4.9 2.5 2.5.9-.4 2.6L21 12l-1.5 1.6.4 2.6-2.5.9-.9 2.5-2.6-.4L12 21l-1.9-1.8-2.6.4-.9-2.5-2.5-.9.4-2.6L3 12l1.5-1.6-.4-2.6 2.5-.9.9-2.5 2.6.4z" fill="currentColor"/><circle cx="12" cy="12" r="2.6" stroke="white" stroke-width="1.8"/>
Sidebar
  off: <rect x="3" y="4.5" width="18" height="15" rx="3"/><path d="M9 4.5v15"/>
  on:  <path d="M3 7.5a3 3 0 0 1 3-3h3v15H6a3 3 0 0 1-3-3z" fill="currentColor"/><rect x="3" y="4.5" width="18" height="15" rx="3"/>
Preview
  off: <path d="M2.5 12c2-4.2 5.4-6.5 9.5-6.5s7.5 2.3 9.5 6.5c-2 4.2-5.4 6.5-9.5 6.5S4.5 16.2 2.5 12z"/><circle cx="12" cy="12" r="3"/>
  on:  <path d="M2.5 12c2-4.2 5.4-6.5 9.5-6.5s7.5 2.3 9.5 6.5c-2 4.2-5.4 6.5-9.5 6.5S4.5 16.2 2.5 12z" fill="currentColor"/><circle cx="12" cy="12" r="2.8" stroke="white" stroke-width="1.8"/>
Notes pane
  off: <path d="M11 3.5a7.3 7 0 0 0-6.5 10.3L3.5 17.5l3.9-1A7.3 7 0 1 0 11 3.5z"/><path d="M19.4 11.8a5.3 5.3 0 0 1-1 6.6l.9 2.6-2.9-.8a5.4 5.4 0 0 1-4.6-.6"/><circle cx="7.8" cy="10.5" r=".6" fill="currentColor"/><circle cx="11" cy="10.5" r=".6" fill="currentColor"/><circle cx="14.2" cy="10.5" r=".6" fill="currentColor"/>
  on:  <path d="M11 3.5a7.3 7 0 0 0-6.5 10.3L3.5 17.5l3.9-1A7.3 7 0 1 0 11 3.5z" fill="currentColor"/><path d="M19.4 11.8a5.3 5.3 0 0 1-1 6.6l.9 2.6-2.9-.8a5.4 5.4 0 0 1-4.6-.6"/><circle cx="7.8" cy="10.5" r=".6" fill="white" stroke="white"/><circle cx="11" cy="10.5" r=".6" fill="white" stroke="white"/><circle cx="14.2" cy="10.5" r=".6" fill="white" stroke="white"/>
Folder pane
  off: <path d="M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2h7.2a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>
  on:  <path d="M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2h7.2a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" fill="currentColor"/><path d="M4.5 10h15" stroke="white" stroke-width="1.6"/>
Highlight
  off: <path d="M13.6 4.9a2 2 0 0 1 2.8 0l2.7 2.7a2 2 0 0 1 0 2.8L11 18.5H7.5l-2-2V13z"/><path d="M10 8.5l5.5 5.5"/><path d="M3.5 21h8"/>
  on:  <path d="M13.6 4.9a2 2 0 0 1 2.8 0l2.7 2.7a2 2 0 0 1 0 2.8L11 18.5H7.5l-2-2V13z" fill="currentColor"/><path d="M10.3 8.8l4.9 4.9" stroke="white" stroke-width="1.6"/><path d="M3.5 21h8"/>
Select (Reader pointer tool)
  off: <path d="M5.5 4.8l13.3 5.1a.6.6 0 0 1 0 1.1l-5.6 2.1-2.1 5.6a.6.6 0 0 1-1.1 0L4.8 5.5a.5.5 0 0 1 .7-.7z"/>
  on:  <path d="M5.5 4.8l13.3 5.1a.6.6 0 0 1 0 1.1l-5.6 2.1-2.1 5.6a.6.6 0 0 1-1.1 0L4.8 5.5a.5.5 0 0 1 .7-.7z" fill="currentColor"/>
Draw
  off: <path d="M3.5 17c2.5-5 4.5-9.5 6.5-9.5s-.5 9 2.5 9 3.5-6 8-6.5"/>
  on:  <rect x="1.5" y="3.5" width="21" height="17" rx="5" fill="currentColor"/><path d="M4.5 16c2.3-4.3 4-8 5.7-8s-.5 7.7 2.2 7.7 3-5 7-5.5" stroke="white"/>
Pin
  off: <path d="M9 3.5h6M10 3.5v5.2L7 13h10l-3-4.3V3.5M12 13v7.5"/>
  on:  <path d="M10 3.5h4v5.2L17 13H7l3-4.3z" fill="currentColor"/><path d="M9 3.5h6M12 13v7.5"/>
Back
  <path d="M14.5 6l-6 6 6 6"/>
Forward
  <path d="M9.5 6l6 6-6 6"/>
Search
  <circle cx="11" cy="11" r="6.5"/><path d="M16 16l4 4"/>
Add
  <path d="M12 5v14M5 12h14"/>
Focus
  <path d="M4 9V6.5A2.5 2.5 0 0 1 6.5 4H9M15 4h2.5A2.5 2.5 0 0 1 20 6.5V9M20 15v2.5a2.5 2.5 0 0 1-2.5 2.5H15M9 20H6.5A2.5 2.5 0 0 1 4 17.5V15"/>
Milestone
  <path d="M5.5 21V4.5"/><path d="M5.5 4.5h11.3a.7.7 0 0 1 .6 1L15.5 9l1.9 3.5a.7.7 0 0 1-.6 1H5.5"/>
Restore
  <path d="M4.5 13.5A7.5 7.5 0 1 0 7 7.2L4.5 9.5"/><path d="M4.5 5v4.5H9"/>
Sync
  <path d="M19.5 10A7.8 7.8 0 0 0 5.6 7.5L4.5 9"/><path d="M4.5 5v4h4"/><path d="M4.5 14a7.8 7.8 0 0 0 13.9 2.5L19.5 15"/><path d="M19.5 19v-4h-4"/>
Account
  <circle cx="12" cy="8" r="4"/><path d="M5 19.5c0-3.3 3.1-5.5 7-5.5s7 2.2 7 5.5a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1z"/>
Copy
  <rect x="8.5" y="8.5" width="11.5" height="11.5" rx="3"/><path d="M15.5 8.5V7a3 3 0 0 0-3-3H7a3 3 0 0 0-3 3v5.5a3 3 0 0 0 3 3h1.5"/>
New window
  <path d="M14 4h6v6M20 4l-8.5 8.5"/><path d="M18 14v3a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V9a3 3 0 0 1 3-3h3"/>
Link
  <path d="M10 14a4 4 0 0 0 5.7 0l3.1-3.1a4 4 0 0 0-5.7-5.7l-1.2 1.2"/><path d="M14 10a4 4 0 0 0-5.7 0l-3.1 3.1a4 4 0 0 0 5.7 5.7l1.2-1.2"/>
More
  <circle cx="5.5" cy="12" r="1.5" fill="currentColor"/><circle cx="12" cy="12" r="1.5" fill="currentColor"/><circle cx="18.5" cy="12" r="1.5" fill="currentColor"/>
Close
  <path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>
Done
  <path d="M5 12.5l4.5 4.5L19 7.5"/>
Warning
  <path d="M10.3 4.6a2 2 0 0 1 3.4 0l7 12.2a2 2 0 0 1-1.7 3H5a2 2 0 0 1-1.7-3z"/><path d="M12 9.5v4M12 16.8v.1"/>
Import
  <path d="M12 4v10M8 10.5l4 4 4-4"/><path d="M5 14.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-3.5"/>
Filter & sort (16 px, toolbar)
  <path d="M4 7h16M7 12h10M10 17h4"/>
Select mode (17 px icon button: Library, Citations)
  off: <circle cx="12" cy="12" r="8.5"/><path d="M8.5 12.2l2.4 2.4 4.6-4.8"/>
  on (button fill #1D1D1F): <circle cx="12" cy="12" r="8.5" fill="white" stroke="white"/><path d="M8.5 12.2l2.4 2.4 4.6-4.8" stroke="#1D1D1F"/>
Create "+" (16 px, white on #2F6BEB)
  <path d="M12 5v14M5 12h14" stroke-width="2.2"/>
```

Mapping: All Papers / All Notes / Templates use their own glyphs above (not Library / Notes). Reader tool
"Comment" uses the "Notes pane" glyph; Write right-pane "Paper" uses the "Reading" glyph.
