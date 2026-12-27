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
| `project_settings_update(project_id, change) -> ProjectSettings` | one change (`{ setting: "due", value: "2027-03-15" }`) in `thesis.toml`; an override with `value: null` = use the general setting | settings-core |

`Bootstrap.shortcuts` holds the same changes for the first paint (native). `Settings.shortcuts` is the raw `[shortcuts]` table, so all places that write
`settings.toml` keep it; it is not in the UI type. `settings_update` always keeps the stored table: a settings page with an old copy must not undo a
changed key.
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

**Approved by the owner 2026-12-27** (gate 2). File `01M6KMWEXRH83MJCS6E719RBDK`, page `p-C-0`, row at y 23360. Pictures:
`.context/13/design/<code>.png` and side frames `<code>-notes.png` in the lead worktree `/Users/juliusluckefahr/conductor/workspaces/paper-writer/tel-aviv`.
| Code | Board | Code | Board |
|---|---|---|---|
| 20A | a3BEM | 20H | a3HB7 |
| 20B | a3CGS | 20I | a3HTD |
| 20C | a3DA5 | 20J | a3IDL |
| 20D | a3E36 | 20K | a3IVF |
| 20E | a3EWR | 20L | a3J9Y |
| 20F | a3FVN | 20M | a3JPS |
| 20G | a3GKF | | |

"Writing language" moves from Account to "New projects" (owner). It stays in `profile.toml`.

**Values (keyboard).** Outline of a used key 1.5 px inset: General `#2F6BEB`, Navigation `#2E8A7A`, Writing `#B04A9B`, Research `#F08C00`, History
`#2BAE4F` (make tokens, reuse existing ones where they are equal). Radius 6, gap 6. Free key: `0 0 0 .5px #00000029, 0 1px 0 #0000001F`. Fixed key: fill
`#ECEDF0`, letter `#8E8E93`, name `#77777C`, no shadow, no lock. Name 10/12 px, weight 590, `#6E6E73` (long names 9 to 9.5). Letter 12.5 px (11.5 for longer
labels), weight 510, used `#1D1D1F`, free `#3A3A3C`. Key width: 1u = (keyboard width + 6) / 14.5 - 6; wider keys = units x (1u + 6) - 6.
Panel on this page: 1300x882 in the 1520x930 window, sidebar 220, side padding 44, keyboard 976 wide, key height 48, F row 28. In a 1100 px window: panel
1060x680, sidebar with icons only (56), padding 28, keyboard 932, key height 40, F row 24. Switch below a window width of about 1240 px.

**Owner round 1 (2026-12-27)** is in the issue file ("Gate 2, first round") and applies to every board.

**Group 1: the Settings page "Keyboard shortcuts"** (under "All projects"; the panel is larger on this page)
1. **20A Shortcuts — Keyboard**: German Mac keyboard, ⌘ held. Used = white with an outline in the group's color and a short name, free = empty,
   fixed = grayed out without a lock. Below it the list: one shortcut per line, one section per group.
2. **20B Press the new keys**, 3. **20C Already used**, 4. **20D Changed**, 5. **20E Windows**, 6. **20F No result**, 7. **20G Narrow window**
   (1100 px): the same states on this page.

**Group 2: Settings.** Sidebar: "All projects", a separator, "This project" with a blue title. No tinted boxes. Under every title: "Applies to all
projects on this Mac" or "Only in Adaptive Retrieval. Saved with the project."
8. **20H New projects**, 9. **20I Project**, 10. **20J Project writing** (one override), 11. **20K Project backup**, 12. **20L No open project**,
13. **20M Search**: results for all projects, a separator, results for this project.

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
- Owns: `crates/app/src/{menu,keyboard_layout,devinput,state}.rs`, `commands/{shortcuts,settings,app}.rs`, the shortcut part of `core/settings.rs`, `crates/search/src/providers.rs`.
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
Outcome: §3 as a page of Settings.
- Owns: `ui/src/shell/KeyboardShortcutsSheet.*` (removed; Help and ⌥⌘K open the page), new `ui/src/features/shortcuts/**` with the page, registered
  through `registerSettingsPane`. The panel's size per page and the sidebar entry belong to `settings-ui`.
- Tests: record, cancel, remove, replace with Undo, reset all; pause ends on Esc, click elsewhere, window blur and unmount; all by keyboard and with
  a screen reader (`LiveRegion`).

### finish (wave 3)
Outcome: every acceptance criterion has a test or a written proof; §5 docs.
- All `--screen` links with every shortcut removed; every command through a real key press in the app; Windows clippy, Linux box tests; speed numbers;
  user page, guide tables, `CHANGELOG.md`, `ROADMAP.md`.
