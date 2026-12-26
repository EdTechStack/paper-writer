# Issue 13: agent brief

Issue file: `docs/plan/13-own-shortcuts.md` (section numbers below mean that file). Status: `docs/plan/13-status.md`.
Lead branch: `tel-aviv/issue-13-orchestration`.

## Goal
Every command's shortcut can be changed on a picture of the user's own keyboard, and every place that shows a shortcut follows at
once. Settings say on every page whether they change all projects or only this one.

## Owner decisions (2026-12-26, gate 1)
See "Owner decisions" in the issue file: K1–K7 and S1–S4 as recommended, one pull request, ⌘[ / ⌘] = Back / Forward, nothing is
pushed.

## Shared rules
- Read order: `CLAUDE.md`, `.claude/orchestrate.md`, this brief, your sections of the issue file.
- **Never push.** This overrides the general worker rule: commit to your local branch only. No CI, no pull request, no issues.
- Without changes by the user, every shortcut and label stays as it is today on all three systems, except F3 and F6.
- **Ownership across issues: overview §13.2.** `scaffold.rs`, `CreateProjectParams`, onboarding stage, New Project, the citation style picker belong
  to Issue 11; paper import to 14; Tab stops and the document bar to 12. The page "New projects" uses today's plain style menu.
- One key map. No second list of commands, labels or keys anywhere, also not in Rust: `menu.rs` keeps ids and labels, the UI sends the
  keys. `keyboardMap.ts` stays the source; the user's changes live in one store beside it.
- UI words through `t()` with `{ mac, windows, linux }` where they differ. `bindings.ts`: never by hand, run `cargo bindings`.
- Demo data lives in `fixtures/demo` (`tw-demo`), never in the UI. `--screen` uses a fixed keyboard layout.
- Windows from the Mac: `cargo xwin clippy` (see `CLAUDE.md`); Linux: `scripts/linux.sh`, one build at a time, only slices `native` and
  `finish`.
- `Cargo.lock`, bindings and `i18n/en` are shared: small commits, merge the lead often.

### Contract (committed on the lead before wave 1; it compiles)
**Key text** (`settings.toml`, IPC): `mod+shift+e`. Modifiers in this order: `mod` (⌘ / Ctrl), `ctrl` (only ⌃ on the Mac), `alt`, `shift`.
Then one key: a printed sign (`e`, `[`, `+`) or a named physical key (`1`, `left`, `f12`, `space`, `numpadadd`). Parsed and written in one
place, `ui/src/shell/keyText.ts`; Rust stores it as text and turns it into an accelerator only for the menu.

**IPC**
| Command | Does | Slice |
|---|---|---|
| `shortcuts_get() -> Record<id, string[]>` | the user's changes only | native |
| `shortcuts_set(changes: Record<id, string[] \| null>) -> Record<id, string[]>` | `null` = back to standard, `[]` = no shortcut; emits `settings://shortcuts` | native |
| `menu_set_shortcuts(items: { id, keys: string \| null }[])` | Mac menu (rebuilt, see below); an unreadable text is an error, never dropped; no-op elsewhere | native |
| `keyboard_layout() -> KeyboardLayout { source, shape: "ansi" \| "iso" \| "jis", keys: { code, label, shifted }[] }` | the real layout; `source: "fallback"` = US labels | native |
| `project_settings_get(project_id) -> ProjectSettings` | kind, field, due, page limit, status, folder, engine, overrides | settings-core |
| `project_settings_update(project_id, patch) -> ProjectSettings` | writes `thesis.toml`; an override set to `null` = use the general setting | settings-core |

`settings_update` never touches `[shortcuts]`: a settings page with an old copy must not undo a changed key.
Project overrides in `thesis.toml`: `[writing] spell_languages = ["de_DE"]`; the default export stays the existing `default = true` in
`[[export.presets]]`. "Use general setting" clears the mark and keeps the user's own presets.

**UI** (`ui/src/shell`)
- `COMMANDS`: `{ id, label, group, place, defaults, locked? }`; places `everywhere | editor | notes | reader | history`.
- `SHORTCUTS[id]`: Solid store, `string | undefined`. `withShortcut(text, id)` gives "Search (⌘F)" or "Search".
- `matchCommand(event, place)`: the one matcher, for the shell and the features. `editorKeys(place, handlers)`: CodeMirror keymap in a compartment.
- `shortcuts.ts`: `setShortcut(id, keys)`, `resetShortcut(id)`, `resetAllShortcuts()`, `changedShortcuts()`, `usedBy(keys, place)`,
  `checkKeys(id, keys)` → ok or the reason it is refused, `pauseShortcuts()` → resume function (recording; also turns the Mac menu keys off).

### Proved in the real app (2026-12-26, macOS)
Real key events through `NSApplication::sendEvent`: 16 rounds of 10 keys (⌘K, ⌘S, ⌘E, ⌥⌘K, ⇧⌘A, ⌘W, ⌘M, ⌘C, ⌘A, ⌘Z), menu keys on and off. With a
capture-phase listener that calls `preventDefault` the page saw all 160, and the menu never fired.
- **`MenuItem::set_accelerator(None)` does nothing on the Mac** (muda 0.22.3 ignores `None`, no error): the old key keeps working. So
  `menu_set_shortcuts` and the pause **rebuild the menu** (`menu::build` with the current keys, then `app.set_menu`) on the main thread.
- In an earlier run, with app overlays open, ⌘C and ⌘A did not reach the page once while the menu keys were on. So recording always
  switches the menu keys off and does not rely on the page alone.
- ⌘C, ⌘M, ⌘Q and the like are the system's own menu items. They stay on during recording and are locked keys.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, in this order, in one new row at **y 23360**, starting at x 0. Issues 11 (y 20880) and 12 (y 22120) add rows at the same
time: check that yours is free. Codes `20A` to `20M` are reserved for this issue. Duplicate the closest board, same 1520×930 frame. Side frames
beside a board hold states and exact values.

**Group 1: Keyboard Shortcuts** (from 12A; Windows from 16D). Sheet about 1040 px wide, inside the 1520×930 window. Top: search and place filter
(All, Everywhere, Writing, Reading, History). Middle: the keyboard. Below: the scrolling list. Footer: "Reset all…", Done.
1. **20A Shortcuts — Keyboard**: Mac, German QWERTZ (ISO), ⌘ held. Used keys carry the group colour and a short name, free keys are empty,
   locked keys are grey with a lock. Side frames: no modifier held; one key in each state (used, free, locked, pointed at, pressed); click on
   a used and on a free key ("Free · Choose a command…"); a list row with and without a shortcut ("Add").
2. **20B Shortcuts — Press the new keys**: one row records, pressed keys light up. Side frames: every refusal with its reason (system key, locked
   key, plain letter for a text command, Ctrl+Alt on a PC, ⌥ + key in the editor); hint "Esc cancels, ⌫ removes".
3. **20C Shortcuts — Already used**: "⌘E is used by Export PDF. Replace it?" Replace / Cancel. Side frame: the toast with Undo.
4. **20D Shortcuts — Changed**: a changed row (dot, Reset with the standard keys) and a row without a shortcut. Side frames: "Reset all…" question
   with the number of changes; an update brought a new shortcut that the user already uses.
5. **20E Shortcuts — Windows**: German PC keyboard, Ctrl labels, bottom row with Ctrl, Win, Alt, AltGr.
6. **20F Shortcuts — No result**: search without a match.
7. **20G Shortcuts — Narrow window**: the sheet in the smallest window, 1100 px wide.

**Group 2: Settings** (from 10A and 10B). Sidebar groups "All projects" ("On this Mac") and "This project" (name, project icon, own tint). Under
every title: "Applies to all projects on this Mac" or "Only in Adaptive Retrieval. Saved with the project."
8. **20H Settings — New projects**: folder, language, engine, Typst version, citation style, backup; "Existing projects don't change."
   Side frame: the Editor page with the row "Keyboard shortcuts · Change…".
9. **20I Settings — Project**: kind, field, due date, page limit, status, folder; link to Document Settings. Side frames: the date field open, no
   due date, the note that a new kind never changes the template or text.
10. **20J Settings — Project writing**: spell check "Only here: German · Use general setting", default export "Same as all projects (University
    submission) · Change", Typst version. Side frame: a LaTeX project (link to the compiler in Document Settings).
11. **20K Settings — Project backup**: today's Sync & Backup (10B) in its new place.
12. **20L Settings — No open project**: the project group shows one line, "Open a project to see its settings".
13. **20M Settings — Search**: results from both groups, each with its group. Side frame: old names ("Sync", "Library & PDFs") still find the page.

## Slices
Worktrees `.context/tmp/13-<slice>`, branches `13/<slice>`.

### map (wave 1)
Outcome: §1 without the native menu and the feature keys: one map that can change, the store `SHORTCUTS`, commands without a shortcut, one key = one
effect (F6), the PC menu bar follows.
- Owns: `ui/src/shell/**` except `KeyboardShortcutsSheet.*`; the lines that read `SHORTCUTS` or `KEY_LABELS` in all features.
- Tests: every changeable command gets a free key, runs once, resets; today's labels on Mac, Windows and Linux unchanged (snapshot taken before the
  change); `@ { } [ ] \\ | ~ €` with AltGr never match or pass `checkKeys`; a removed shortcut leaves no `undefined`, `()` or empty key cap.

### native (wave 1)
Outcome: §2, the Mac menu (F2), the ⌘K list (F3), `keyboard_layout()` on three systems, a settings file with one bad value keeps all others (F7).
- Owns: `crates/app/src/{menu,keyboard_layout,devinput}.rs`, `commands/{shortcuts,keyboard}.rs`, the shortcut part of `core/settings.rs` and
  `state.rs`, `crates/search/src/providers.rs`.
- `devinput::key` learns modifiers and goes through `NSApplication::sendEvent`, so tests reach the menu like a real key.
- Tests: bad and unknown entries stay in the file and change nothing else; layouts ABC-QWERTZ, US, French AZERTY on the Mac; accelerator parser.

### settings-core (wave 1)
Outcome: the Rust half of §4: `project_settings_get/update`, overrides, spell check and export use them, email text (P7).
- Owns: `crates/core/src/project/**`, `commands/projects.rs`, new `commands/project_settings.rs`, `services/{projects,export}.rs` (overrides only),
  `services/write/spell.rs`, the non-shortcut part of `core/settings.rs`, `panes/Account.tsx` (P7 only).
- A new German project starts with German spell check (written when the manifest is made in `services/projects.rs`; `scaffold.rs` is Issue 11's).
- Tests: a project change leaves `settings.toml` and other projects byte-identical and the other way round; comments in `thesis.toml` survive;
  History shows the change; `projects://changed` is sent.

### feature-keys (wave 2, needs `map`)
Outcome: F4: editor, LaTeX, notes, reader and History ask the map. Changing a key keeps the undo history.
- Owns: `ui/src/features/{write,reader,history,notes}/**` (key handling only), `ui/src/lib/editorKeys.ts`.
- The editor library's own keys are listed as locked and stay as they are, except ⌘[ and ⌘].

### settings-ui (wave 2, needs `settings-core`; boards 20H–20M)
Outcome: the UI of §4.
- Owns: `ui/src/features/{settings,sync}/**`, the "Project Settings…" command (File menu, ⌘K, project menu, switcher), links from backup notices,
  History and Document Settings.
- Tests: every field of `Settings` and of the project has exactly one page; every old pane name finds its page.

### keyboard-ui (wave 2, needs `map`, `native`; boards 20A–20G)
Outcome: §3.
- Owns: `ui/src/shell/KeyboardShortcutsSheet.*`, new `ui/src/features/shortcuts/**`.
- Tests: record, cancel, remove, replace with Undo, reset all; pause ends on Esc, click elsewhere, window blur and unmount; all by keyboard and with
  a screen reader (`LiveRegion`).

### finish (wave 3)
Outcome: every acceptance criterion has a test or a written proof; §5 docs.
- All `--screen` links with every shortcut removed; every command through a real key press in the app; Windows clippy, Linux box tests; speed numbers;
  user page, guide tables, `CHANGELOG.md`, `ROADMAP.md`.
