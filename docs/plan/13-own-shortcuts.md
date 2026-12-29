# Issue 13: Your own shortcuts, and clearer Settings

> Read `00-overview.md` first. Requires Issues 8 and 9 (merged). Added 2026-12-26 (owner).
> Runs in parallel with Issues 11, 12 and 14 (rules: overview §13.2).
> Source: `ROADMAP.md` › Up next, **Your own shortcuts**: "Change any shortcut and see every combination on an on-screen
> keyboard." Owner: "a bit like how you change your keybinds in PC games."
> Part B, Settings (§4), added by the owner the same day: "make it very clear what settings are project specific or general".
> Design first: the screens in §3 and §4 go to Paper and get the owner's approval before code.

## Goal (plain words)
- One screen shows a **keyboard that looks like the user's own** (QWERTZ, QWERTY, AZERTY; Mac or PC keys). Used keys are
  coloured, free keys are empty. Hold ⌘ or ⇧ and the picture changes to what those combinations do.
- To change a shortcut: click it, **press the new keys**, done. If the keys are taken, the app says by what and offers to
  replace it, like a game's controls menu.
- The new keys work at once, and **every place that shows a shortcut shows the new one**: menus, ⌘K, tooltips, hints.
- Nothing can be broken for good: one shortcut or all of them go back to standard with one click.
- **Settings**: before changing something, everybody can tell whether it changes **all projects** or **only this one**.

## What exists today
`ui/src/shell/keyboardMap.ts` is already the one source for the app's bindings, their labels and the Keyboard Shortcuts
sheet (⌥⌘K on the Mac, Alt+K elsewhere; boards 12A and 16D). It handles German keyboards and AltGr correctly. We build on
it; no second system.

What stands in the way (checked in the code 2026-12-26):

| # | Finding | Where |
|---|---|---|
| F1 | The labels are computed **once at start**. About 20 places read `SHORTCUTS[…]!` and assume that a shortcut always exists. | `keyboardMap.ts` (`SHORTCUTS`), its callers |
| F2 | The **Mac menu bar has its own copy** of every shortcut. If only our map changed, the old keys would still work through the menu. | `crates/app/src/menu.rs` |
| F3 | The **⌘K list has a third copy**, written with Mac symbols. So on Windows and Linux it shows `⌘⇧N` instead of `Ctrl+Shift+N`. **Bug, not released yet.** | `ACTIONS` in `crates/search/src/providers.rs` |
| F4 | Many keys are **fixed inside features**: bold, italic, headings, figure, comment, quick fix, spelling, F12 in the editor; G, N, Q, 1–4 in the reader; J and K in History. | `write/editor/format.ts`, `write/latex/syntax.ts`, `write/intel/**`, `reader/**`, `history/**`, `notes/NoteBody.tsx` |
| F5 | The editor library brings **about 50 keys of its own** that no list shows (⌘D, ⌘U, ⇧⌘K delete line, ⌥↑ move line, …). | CodeMirror `defaultKeymap`, `searchKeymap`, `historyKeymap`, `foldKeymap` |
| F6 | One key can do **two things at once**: in the editor, ⌘[ removes an indent **and** goes Back. The app's key handler does not check whether the editor already used the key. **Existing bug** (from the code; confirm in the app). | `installKeyboard()` in `shell/actions.ts` |
| F7 | One unreadable value in `settings.toml` makes the app start with **all settings on default**. | `AppState::new` (`unwrap_or_default`) |

F3 and F6 are small. The owner has small fixes done separately (2026-12-26): check `main` first, fix here only what is left.

## Owner decisions (gate 1, 2026-12-26)
All recommendations K1–K7 and S1–S4 below are **confirmed**. Also decided:
- **One pull request** for the whole issue (steps 1 and 2 and Settings together), not one per step.
- ⌘[ and ⌘] mean **Back and Forward** everywhere, also in the editor. Tab and ⇧Tab change the indent.
- The owner alone judges the Settings boards at gate 2; there is no test with five people.
- **Nothing is pushed** before the owner has seen the result. Windows and Linux are checked from the Mac until then.

**Gate 2, first round (2026-12-27).** The owner likes the layout, the groups with colors, "All projects" first and "This project" below, and
the search with marked words. These points change the plan and win over the text below:
- **Shortcuts are a page of Settings** under "All projects", with the keyboard right on it (changes K2). The panel grows for this page. Help ›
  Keyboard Shortcuts and ⌥⌘K / Alt+K open this page; the separate sheet goes away.
- **Calmer keyboard:** used keys are white with an outline in the group's color, no colored fill. Fixed keys are only grayed out, without a
  lock.
- **The list has one shortcut per line** over the full width. Each group is its own section, one below the other, no second column.
- **No tinted boxes in Settings:** "This project" is a group like "All projects", set apart by a separator and a blue title. Its icons sit on
  the same line as the others.
- **Search:** first the results for all projects, then a separator, then the results for this project. No box.

| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| K1 | What is "any shortcut"? | **Every command of the app, the editor, the reader and History**, including commands without a shortcut today (Back up now, Compare with last milestone, …). **Fixed:** typing keys (↩, Tab, Esc, arrows, `@`), standard editing (⌘C X V Z A) and system keys (⌘Q, ⌘H, Alt+F4). Fixed keys are shown with a lock. | Changing ↩ or ⌘C only breaks things. The editor library's own keys (F5) are visible but locked in this version. |
| K2 | Where does it live? | **The existing Keyboard Shortcuts sheet becomes the editor**: keyboard on top, list below. Settings gets a row "Keyboard shortcuts · Change…" that opens it. | One place to look up and change. Alternative: a separate Settings pane, which would be a second list and too narrow for a keyboard. |
| K3 | The keys are already taken | **Ask, then replace:** "⌘E is used by *Export PDF*. Replace it?" The other command loses its key and is marked "No shortcut". | How games do it. Alternative: refuse, which forces people to free the key first. |
| K4 | How many shortcuts per command? | **One.** Built-in extra keys (⌘+ and ⌘=) stay until the user changes that command. | Games often have two columns; here it doubles the screen for little gain. The file format allows several, so it can come later. |
| K5 | Same key in different places | **Allowed when they can't meet**: N can mean "note" in the reader and something else in History. A global shortcut meets everything. | Like "on foot" and "in a vehicle" in games. |
| K6 | Keys without ⌘/Ctrl/Alt | Only for commands that work **outside text** (reader, History), plus F1–F12 everywhere. | Otherwise a letter could no longer be typed. |
| K7 | Ready-made sets (VS Code, Overleaf, Word, Vim) | **Later.** | First see what people change. |
| S1 | How do we separate general and project settings? | **Two groups in the Settings sidebar: "All projects" and "This project", with the project's name.** Each page repeats it in one line under the title. | Both are visible at once. Alternative: a switch at the top, which hides one half and is easy to miss. |
| S2 | What about defaults ("citation style for new projects")? | **One page "New projects"** in the general group: "Existing projects don't change." | Defaults cause most of the confusion: they look like they change the open project. |
| S3 | Does Document Settings move into Settings? | **No.** What is visible **on the page** stays there, next to its live preview. "This project" holds the rest and links to it. | One big project page would lose the preview. |
| S4 | Can a project override a general setting? | **Only two: spell-check languages and default export.** Shown as "Same as all projects" until changed. | Overrides everywhere are powerful, but nobody can then say which value counts. |

---

## 1. Step 1: One map that can change
- [x] **Every changeable command is in `keyboardMap.ts`** with an id, a label, a group and a **place** (`everywhere`,
      `editor`, `notes`, `reader`, `history`). The feature keys of F4 become actions there (`editor.bold`, `reader.quote`, …);
      the features ask the map instead of comparing `e.key`. Typst and LaTeX share the ids.
- [x] Current map = defaults for this platform + the user's changes. `SHORTCUTS` becomes a Solid store with the same name,
      so callers inside components update by themselves. Check the few that read it once at start (for example
      `onboarding/steps/AllSet.tsx`).
- [x] **A command may have no shortcut** (F1): remove every `SHORTCUTS[…]!`. Texts such as "Search (⌘F)" get a form without
      the brackets; never show `undefined` or `()`.
- [x] Editor keys: the CodeMirror keymap is built from the map and swapped live through a compartment, also in notes. No
      editor restart, no lost undo history.
- [x] One key, one effect (F6): the app's handler ignores events that are already handled (`defaultPrevented`). Then
      ⌘[ in the editor is only one of the two: recommended **Back**, because the menu says so; Tab and ⇧Tab indent.
- [x] **Mac menu** (F2): `menu.rs` keeps ids and labels; the UI sends the shortcuts at start and after each change
      (`menu_set_shortcuts`, Mac only → the menu is rebuilt, because
      `MenuItem::set_accelerator(None)` silently keeps the old key). Tauri **silently drops** a text it can't read, so the
      command parses it first and returns an error.
- [x] **⌘K list** (F3): remove the shortcut texts from `providers.rs`; the UI fills them in from `SHORTCUTS` by action id.
- [x] Preview and Notes windows follow changes at once (event `settings://shortcuts`).

## 2. What is saved
Only differences from the standard, in `settings.toml` (add to overview §5.1):

```toml
[shortcuts]
"export.pdf" = ["mod+e"]        # changed
"backup.now" = ["mod+shift+b"]  # had none before
"go.reading" = []               # switched off
```

- [x] `mod` = ⌘ on the Mac, Ctrl elsewhere. Letters and signs follow the **printed letter**; digits, arrows and F keys follow
      the **physical key**: the same rules `Combo` uses today, so it stays right after a change of keyboard layout.
- [x] Read it forgivingly (F7): an unknown command or bad key is ignored and logged, kept in the file, and never affects other
      settings.
- [x] If an update brings a new standard shortcut that the user already uses, **the user's choice wins**; the new command
      starts without a key and is marked in the list.

## 3. Step 2: The screen
**Layout.** The sheet grows from 680/820 to about 1040 px (it must fit the 1100 px minimum window). Top: search and place filter
(All, Everywhere, Writing, Reading, History). Middle: keyboard. Below: the list from 12A, scrollable. Footer: "Reset all…"
and Done.

### Keyboard
- [x] Draws the real layout: labels from the system, ISO/ANSI shape, Mac or PC bottom row. No number block.
- [x] Used keys carry the group's colour and a short name; free keys are empty; fixed keys are only grey (gate 2: no lock).
- [x] **Holding ⌘, ⌥, ⇧ or Ctrl shows that layer** while held. Clicking the modifier on screen keeps it on, so it also works
      with the mouse. Without modifiers the keyboard shows single keys.
- [x] Click a key → its uses in the current layer, or "Free · Choose a command…".
- [x] Pointing at a list row lights up its keys, and the other way round.

### Changing a shortcut
- [x] Click a row's key cap → "Press the new keys…". Keys light up on screen as they are pressed; releasing a complete
      combination takes it. **Esc** cancels, **⌫** removes the shortcut. Clicking elsewhere cancels.
- [x] While recording, nothing else reacts: no action runs, and the Mac menu's shortcuts are off (or ⌘K would open the search
      instead of being recorded). They come back however recording ends, also when the window loses focus.
- [x] Taken keys → K3 with **Replace** and **Cancel**. Replace is one step with Undo.
- [x] Refused, always with the reason: system keys, locked keys, a plain letter for a text command, **Ctrl+Alt on Windows and
      Linux** (that is AltGr: how `@ { [ ] }` are typed on German keyboards) and, on the Mac, ⌥ + key alone in the editor
      (types special characters).
- [x] A changed row shows a dot and "Reset" with the standard keys. **Reset all…** asks first and says how many change; Undo in
      the toast.
- [x] Commands without a shortcut are listed too, with "Add".

### Keyboard layout from the system
WebKit has no way to ask for the key labels (`getLayoutMap` was
[declined](https://bugs.webkit.org/show_bug.cgi?id=186680)), so Rust does it for all three systems:
- [x] Command `keyboard_layout()` → physical key → printed sign, plus shape. macOS: Text Input Sources (`UCKeyTranslate`,
      `KBGetLayoutType`; main thread only). Windows: `GetKeyboardLayout` + `MapVirtualKeyExW`. Linux: the GTK keymap (already
      linked). Code in `crates/app/src/keyboard_layout.rs`.
- [x] Ask again when the sheet opens and when the window gets focus (people switch layouts).
- [ ] Not available (some Wayland or remote setups) → US labels, corrected by each key the user presses. Recording works
      without it. The shape can't be detected everywhere on Windows and Linux: ISO for European layouts, else ANSI.

### Accessibility
- [x] Everything works from the list alone, by keyboard and screen reader; the picture is an addition, not the only way.
      Colour is never the only sign (name or lock as well). Changes are announced through `LiveRegion`.
- [x] Reduced motion: keys change without animation. Otherwise only `~/design/motion` springs.

## 4. Part B: Settings, general or only this project
Independent of the shortcuts; can be built and shipped first.

**What is unclear today** (checked in the code 2026-12-26)

| # | Finding | Where |
|---|---|---|
| P1 | **Sync & Backup is only about the open project**, but sits under "Account" beside the app's settings. Without an open project the page is empty. | `sync/SyncPane.tsx` |
| P2 | **The row "Typst version" changes its meaning.** With a project open it changes that project, otherwise it shows the default for new ones. It also says "this thesis" for papers. | `TypstVersionRow` in `panes/Editor.tsx` |
| P3 | "Default citation style" looks as if it changes the open project. In fact it changes nothing (Issue 11, G2). | `panes/Citations.tsx` |
| P4 | "Citation autocomplete" and "Show cite key" are there **twice**, under Editor and under Citations. | both panes |
| P5 | Spell-check languages count for all projects. A German thesis and an English paper share one list. | `EditorSettings::spell_languages` |
| P6 | **Due date, kind and field of study can't be changed** after a project is created. The page limit can't be set at all, although Export reads it. | no command writes them (`commands/projects.rs`) |
| P7 | Account › Email says "Only sent to Unpaywall". In fact it is printed on title pages; Unpaywall gets the other email, from Library & PDFs. **Wrong privacy text, in 0.9.0.** | `panes/Account.tsx`, `scaffold.rs`, `services/import.rs` |

P4 and P7 are small; same rule as for F3 and F6: check `main` first.

**New structure**

| Group | Page | Contents |
|---|---|---|
| **All projects** · "On this Mac" | General | updates, app look, open last project, onboarding |
| | New projects | folder, language, engine, Typst version, citation style, backup on or off: the same questions as New Project (Issue 11 §8) |
| | Editor | font, line numbers, wrap, live preview, spell check, autocomplete, keyboard shortcuts · Change… |
| | Citations & library | cite keys, metadata sources, open-access PDFs, cache, import |
| | LaTeX | installation, packages, disk space |
| | Export | folder, file name, default export, open after export |
| | Account | profile, GitHub, downloaded components |
| **This project** · "Adaptive Retrieval" | Project | kind, field, due date, page limit, status, folder; link "Look, parts and citation style · Open Document Settings" |
| | Writing | spell-check languages, Typst version (LaTeX: link to the compiler in Document Settings), default export |
| | Backup | today's Sync & Backup |

- [x] Every page says it under the title: "**Applies to all projects** on this Mac" or "**Only in Adaptive Retrieval**. Saved with
      the project." The project group has a blue title and a separator above it (no tinted box).
- [x] The rule behind it, also for later settings: **general = `settings.toml` on this computer, project = `thesis.toml`**,
      which travels with the backup and to other computers. Each setting has exactly one home (S4 is the only exception).
- [x] Overrides (S4) show the general value: "Same as all projects (English)" · Change; afterwards "Only here: German" ·
      Use general setting. A new German project starts with German spell check.
- [x] No open project: the group shows one line, "Open a project to see its settings". Never an empty page.
- [x] Search finds both groups; each result carries its group.
- [x] Ways in: ⌘, opens the last page. New command "Project Settings…" (File menu, ⌘K, right-click on a project, switcher).
      Document Settings links back. Links from backup notices and History go to This project › Backup.
- [x] New command `project_settings_update` writes the fields of P6 and the overrides through the usual `thesis.toml` path, so
      History shows them. Changing the kind changes only label and length hint, never the template or text; the page says so.
- [x] Correct the email text (P7), and show each setting once (P4).

## 5. Design (Paper) and docs
- [x] Artboards, from 12A: Mac QWERTZ, ⌘ layer · recording · "already used" · a changed and a removed shortcut · Windows with
      Ctrl labels · search without a result · narrow window (1100 px).
- [x] Artboards for Settings, from 10A and 10B: New projects · Project · Writing with one override · Backup · no open project ·
      search with results from both groups.
- [x] Deep links for each; `--screen` uses a fixed layout, so pictures are the same on every computer.
- [x] User page "Your own shortcuts"; the guide's shortcut tables say "standard keys". `CHANGELOG.md`; move the item in
      `ROADMAP.md` when it ships.

## Acceptance criteria
Proofs: `13-status.md`. Open boxes need a real Windows or Linux computer, or CI.
- [x] Change *Export PDF* to ⌘E: works at once without restart, the old keys do nothing, and menu bar, ⌘K, the Export screen and
      Settings › Export all show ⌘E. Same after a restart.
- [x] A test goes through **every** changeable command: assign a free key, press it, the right action runs exactly once, reset.
- [x] Remove a shortcut: no `undefined`, empty brackets or empty key cap in any screen (automated over all `--screen` links
      with every shortcut removed).
- [x] Without changes, every shortcut and label is the same as before on all three systems, except the F3 and F6 fixes.
- [ ] German keyboard on Windows and Linux: `@ { } [ ] \ | ~ €` type normally with any allowed set of shortcuts, and none of them
      can be recorded as a shortcut.
- [ ] The on-screen keyboard matches the real one on ABC-QWERTZ, US and French AZERTY on the Mac, and on German and US on Windows
      and Linux.
- [x] Bold and headings changed in the settings work in Typst, LaTeX and (bold, italic) in notes.
- [x] A broken `[shortcuts]` table does not change any other setting.
- [x] Settings: every page says whether it changes all projects or only this one. The owner judges it on the Paper boards, before
      code.
- [x] Every setting of 0.9.0 still exists, exactly once, with its value kept. A test lists all fields of `Settings` and of the
      project and fails for one without a page.
- [x] Changing any setting under This project leaves `settings.toml` and all other projects byte-identical, and the other way
      round.
- [x] A due date changed in Settings shows on All Projects at once and comes along when the project is opened elsewhere.
- [x] The sheet opens within 100 ms; typing in the editor is not measurably slower (overview §9 budget).

## Non-goals
Sequences like ⌘K then S, mouse buttons, macros, Vim or Emacs mode, different shortcuts per project, syncing shortcuts between
computers, changing keys of the operating system, shortcuts that work while the app is in the background.

## Risks
- Part B moves things people know. Search must find the old names ("Sync", "Library & PDFs"), and the changelog has the list.
- **Step 1 is the real work**; the keyboard is the visible part. Finish and merge step 1 first: without it, some keys would
  look changeable and do nothing.
- The Mac may handle a key in the menu before the page sees it. Prove recording ⌘K and ⌘S in the real app in the first
  days, before the design is built.
- Issues 11, 12 and 14 add commands and keys. Whichever lands later puts them into the map, not into its own feature.
