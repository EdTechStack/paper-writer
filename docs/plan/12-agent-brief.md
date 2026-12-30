# Issue 12: agent brief

Issue file: `docs/plan/12-reusable-blocks.md` (the numbers § below point there). Status: `docs/plan/12-status.md`.
Lead branch: `basseterre/issue-12-orchestration`.

## Goal
A writer saves a paragraph once as a **block** and inserts it into any project. Fields in it are filled with Tab. An empty field and a
letter without a font are never exported unnoticed. A one-page document can start from a blank Typst page.

## Decisions (owner, gate 1, 2026-12-26)
See "Owner decisions" in the issue file. The ones that are easy to get wrong:
- Blocks live on this computer (`<data>/blocks/`), not in projects. An inserted block is an independent copy.
- A field starts empty (`⟦Name⟧` + warning). Only with **Start with this text** does it get a default.
- Plain-text blocks work in Typst and LaTeX; the others only in their own language. No conversion.
- English and German only. No ready-made blocks. "Save as Block…" is only in menus, never a pop-up at the selection.
- Export with empty fields asks and can go on anyway.

## Shared rules
- **Never push.** This overrides the general worker rule: commit to your local branch only. The owner has not allowed a push.
  Branches of other slices are in the same repository: `git merge 12/<slice>` works without a remote.
- Read order: `CLAUDE.md`, `.claude/orchestrate.md`, this brief, your § of the issue file, overview §13.2.
- **Issues 11, 13 and 14 run at the same time** (overview §13.2). We own the document bar and the editor's Tab stops. Keep out of
  `features/settings/**`, `core/settings.rs`, `scaffold.rs`, New Project, `libraryProvider.ts`, `research/format.ts`. In
  `keyboardMap.ts`, `actions.ts`, `menu.rs`, `menuModel.ts`, `ACTIONS` (`search/providers.rs`), `i18n/en/*`: add own lines only.
- **Names:** action ids `block.save` ("Save as Block…") and `block.insert` ("Insert Block…"), no default shortcut. UI folder
  `ui/src/features/blocks/`. Text keys `blocks.*` in a new `ui/src/i18n/en/blocks.ts`. Say "block" and "field", never snippet, macro,
  placeholder, marker or TOML in the UI.
- **Contract** (`blocks-core` commits it first, as compiling stubs with types; the shape may be refined there, not elsewhere):
  - `templates::blocks`: `Block { id, name, syntax: plain|typst|latex, language, text, fields: [BlockField { name, default? }],
    created, updated }`; a listing that also carries damaged and newer-schema files as their own entries.
  - Commands `blocks_list`, `blocks_check` (selection in an open document → complete or the extended range, syntax, suggested name,
    what it needs from elsewhere), `blocks_save` (new, replace, keep both, edit by id), `blocks_delete` (to the Trash) and its undo,
    `blocks_import`, `blocks_reveal`, `blocks_render` (block + target document → ready text as a list of parts: literal text or
    field, already escaped for the engine, plus "own lines or inline"). Event `blocks://changed`.
  - `placeholders(text)` in `typst-tools` and `latex-tools`, reached through `doc-tools`: every `⟦Name⟧` outside math, code and raw
    text, with its byte range. One implementation per engine; saving, inserting and the warning all use it.
  - Offsets in IPC are UTF-16 like the existing writing commands. The text comes from the open document, not from the file on disk.
- **All rules live in Rust** (completeness, escaping, fields, checks). The UI shows, selects and inserts.
- `escape_markup` turns line breaks into spaces and does not know line starts (`=`, `-`, `+`, `1.`, `/ `). Plain blocks with several
  paragraphs need both handled. Extend the owning function; no second escaper.
- Block files are user data: atomic writes (`tw_core::fsutil`), names from `tw_core::names`, never overwrite or delete a file that can't
  be read, never follow a path from inside a block file.
- Demo data: four blocks (author bio, methods paragraph, declaration, certificate with fields) seeded in `fixtures/demo` by
  `blocks-core`, never in the UI. No database migration in this issue.
- `bindings.ts` conflicts: take either side, then `cargo bindings`.
- `CHANGELOG.md`: one line per visible change, plain words.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, in this order. New boards go in one new row at **y 22120** (issues 11 and 13 may add rows at the same time: check that
the row is free, else go further down, and never touch boards you did not make or that are not named here). Codes are proposals: check
they are unused. States go in side frames on the same board, as in the 17A–17C boards.

### Group 1: 19A Write — Block menu (from 03A)
- **One + button** (owner, 2026-12-26) replaces "New chapter" and "Add figure" in the document bar; there is no third button. Main frame:
  its menu is open.
- One menu, no second level: **New Chapter** ("New Section" where it is called that today), **Add Figure…**, then the part **Blocks**: search
  field, rows with name, first line of the text and a small language label (Text, Typst), this document's language first, a "…" on the
  hovered row. At the bottom, separated: **Save Selection as Block…** (greyed with a hint when nothing is selected) and **Import…**.
  A block is two clicks away. "Insert Block…" in the Edit menu and ⌘K opens the same menu with the cursor in the search field.
- Side frames: row menu (Edit…, Duplicate, Show in Finder, Delete) · empty state that explains the idea with one example · no search result ·
  a damaged file and one "Made with a newer version" · the line "3 LaTeX blocks are not shown" · the document bar at the smallest
  window (1100 px wide, sidebar open, preview open): the chapter title keeps its room.
- Also change **03A** itself: only the + button in place of the two buttons. The other write boards keep their old bar; 03A wins.

### Group 2: 19B Write — Save as Block (sheet; closest: 08B Edit Entry sheet or 05C Save Milestone)
- Name (first words suggested), the text, below it one quiet line on what it needs ("Cites 2 papers. They must be in the other project's
  library too."), Cancel and Save. Fields show as small chips inside the text.
- Side frames: words selected in the text → **Make This a Field** → its name and the switch **Start with this text** · the selection cuts a
  command in half ("Extend Selection") · the name exists (Replace, Keep Both) · the same sheet for editing a block.

### Group 3: 19C Write — Filling in a block (from 03A)
- A certificate paragraph was just inserted into a one-page document. The first field is selected, the others are visible as fields
  still to fill, one is already filled. A quiet hint for Tab, only if it helps. Preview beside it shows the page.

### Group 4: 19D Write — Fill in & missing letters (from 03E)
- Problem list with "Fill in: Service period" (click jumps there) and "3 letters can't be printed with the installed fonts" with the button
  **Use System Fonts** and one line that the document may look different on another computer. These are warnings, not errors: the page
  still shows.
- Side frames: the inline card at the text for each of the two · missing letters when system fonts are already on ("Install a font that has
  them") · LaTeX project with pdfLaTeX (offer: switch to LuaLaTeX).

### Group 5: 19E Export — Fields still empty (from 06A)
- After Export is pressed: "2 fields are still empty" with their names, **Go to First Field** (default) and **Export Anyway**.
- Side frame: missing letters repeated as a quiet note in the sheet.

### Group 6: 00D Templates (change the existing board)
- A **Blank Typst** card beside the other built-in ones, same card style as "Blank LaTeX" on 00D-tex. Nothing else changes.

**Approved by the owner 2026-12-27** (gate 2). File `01M6KMWEXRH83MJCS6E719RBDK`, page "Full Design" (`p-C-0`), row y 22120. Side frames hold the
states and exact words: follow them. PNGs: `.context/12/design/<code>.png`, `<code>-board.png` in the lead worktree.
| Code | Title | Window (board) | Slice | Deep links |
|---|---|---|---|---|
| 19A | Write — Block menu | a36CL (a36CK) | insert | `19A`, `19A-empty`, `19A-none`, `19A-damaged`, `19A-latex` |
| 03A | Write (changed: + button) | 1LAZ-0 (1LAY-0) | insert | `03A` |
| 19B | Write — Save as Block | a3758 (a3757) | save-sheet | `19B`, `19B-field`, `19B-exists`, `19B-cut`, `19B-edit` |
| 19C | Write — Filling in a block | a37RR (a37PA) | insert | `19C` |
| 19D | Write — Fill in & missing letters | a38KM (a38JP) | letters (letters part, `19D-letters`, `19D-tex`), unfilled (`19D`) | |
| 19E | Export — Fields still empty | a39BC (a39BB) | unfilled; letters note: letters | `19E`, `19E-letters` |
| 00D | Templates (changed: Blank Typst card) | 1QDQ-0 (1QDP-0) | blank-typst | `00D` |

Where the build differs from the pictures (owner agreed or picture is only an example):
- **No amber on the preview page.** It shows plain `⟦Name⟧`, like the PDF. Only the editor, the block menu and the save sheet colour fields.
- The letter on 19B to 19E is an example. The real page looks like the Blank Typst template prints it (no centred title, no date on the right).
- 00D: the Import card moves down one row; the shifted icon in the picture is a drawing trick, don't build it.
- + opens the menu without a cursor in the search field; "Insert Block…" (Edit menu, ⌘K) opens it with the cursor there. Only the block list
  scrolls, after about six rows. Without a text file open, Add Figure…, the blocks and Save Selection are grey with a hint.
- Status pill: only empty fields → "2 fields to fill"; any other warning → "2 warnings · line 9".

## Slices
Worktrees `.context/tmp/12-<slice>`, branches `12/<slice>`. Gate 2 passed on 2026-12-27.

### blocks-core (wave 1; first commit = the contract)
Outcome: blocks can be saved, listed, checked, imported, deleted and rendered for a document, from Rust. §1 (rules), §2, §3 (rules).
- Owns: `crates/templates/src/blocks.rs` (or `blocks/`), `crates/app/src/{commands,services}/blocks.rs`, `placeholders` and escaping in
  `crates/{typst-tools,latex-tools,doc-tools}`, `paths.rs` (`blocks` folder), its lines in `events.rs` and `lib.rs`, `fixtures/demo` blocks,
  overview §5.1.
- Tests: round trip of the three acceptance blocks (`50 % of #1, a_b & $5`; formula; `${x}$`; `⟦x⟧` in math); half a command, bracket and
  environment is refused and extended; plain text with several paragraphs and line starts; damaged, newer and 200 files; name clash; a file name
  Windows can't store; the plain block compiled in Typst and LaTeX gives the same words.

### letters (wave 1)
Outcome: letters without a font are reported in Typst and LaTeX, with a fix. §4.
- Owns: `crates/typst-engine/**`, `crates/engine-host` where needed, `crates/latex-host/src/log/**`, `crates/app/src/services/diagnostics.rs`
  and the UI of fixes in `write/intel/diagnostics/**`. Boards 19D (missing letters).
- One warning per document: count, the letters, first place. It must not slow typing: look only at pages that changed, measure a
  100-page document before and after. No protocol change; an older engine simply reports nothing. "Use System Fonts" writes the existing setting and
  compiles again. LaTeX: plain wording, LuaLaTeX offered for pdfLaTeX. Say in the report what the engine release needs.
- Leave a seam in `diagnostics.rs` for project warnings that don't come from the compiler (slice `unfilled` uses it).

### blank-typst (wave 1)
Outcome: "Blank Typst" in the gallery and in New Project makes a one-page document that compiles. §4. Board 00D.
- Owns: `templates/typst-blank/**`, its registration in `crates/templates/src/{lib,embedded,registry}.rs`, the card in
  `features/templates`. `scaffold.rs` belongs to Issue 11: if a line there can't be avoided, keep it to a few lines and report it.
- No title page, no table of contents, no chapters folder; page, font, language (en, de) and citation style. Document Settings, "New chapter" and
  "Add figure" must behave sensibly in it.

### insert (wave 2; needs blocks-core)
Outcome: one + menu in the document bar for chapter, figure and blocks; insert a block from it, the Edit menu or ⌘K and fill its fields with Tab. §1 Insert and Manage, §3. Boards 19A, 03A, 19C.
- Owns: `features/blocks/{BlockMenu,insert,store}*`, `write/DocumentBar.*`, the wiring in `ManuscriptView.tsx`, `write/intel/completion/snippet.ts`,
  the action, menu and palette lines for both commands, `docs/user/blocks.md`.
- The Tab template is built from the parts, not by replacing text. CodeMirror reads `${1…}` as a number and strips `\{`: test names that
  start with a digit and text with `$`, `{`, `}` and `\`. One ⌘Z removes the block, also after Tab was used once.
- Edit… and Save Selection call `openBlockSheet(…)` from `features/blocks/seams.ts` (in the contract commit).

### save-sheet (wave 2; needs blocks-core)
Outcome: save a selection or edit a block, and make fields without typing markers. §1 Save, §3. Board 19B.
- Owns: `features/blocks/{BlockSheet,fields}*`.

### unfilled (wave 2; needs blocks-core and letters)
Outcome: every empty field shows in the problem list, and export asks. §3 last point. Boards 19D (fill in), 19E.
- Owns: the project check in `crates/app/src/services` (own file), `features/export/ExportSheet*` and `ExportView*`, the export lines in
  `commands/export.rs` and `services/export.rs`.
- Looks at all text files of the document, follows typing, and works for Typst and LaTeX. For pdfLaTeX the field warning replaces "Unicode character not
  set up". The question also covers the export page (09A) and names the fields.

## Waves
1. After gate 2: `blocks-core`, `letters`, `blank-typst`.
2. After `blocks-core` is merged: `insert`, `save-sheet`; `unfilled` after `letters` too.
3. Orchestrator: merge, review, all checks, every screen next to its board, the certificate path in the real app.
