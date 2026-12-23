# Issue 8: agent brief

Issue file: `docs/plan/08-windows.md`. Status: `docs/plan/08-status.md`. Lead branch: see `08-status.md`
(pushed as `08/lead`).

## Goal
Paper Writer runs on Windows 11 (x64 and ARM64) with the same design as on the Mac. Only the window frame, menus,
shortcuts, wording and platform services differ. The run ends with a **reviewed build and an installer artifact from
CI**; test releases, the public release and the announcement follow later with the owner, from a checklist.

## Owner decisions (2026-12-23, gate 1)
- **W1** same design; Windows caption buttons top right; one app menu button instead of the menu bar.
- **W2** Windows 11 x64 + ARM64; Windows 10 22H2 best effort, no promise. TeX on ARM64 may be the x64 build.
- **W3** NSIS per-user installer, no admin; Tauri updater. No MSI, no Store.
- **W4** first release unsigned, with clear first-start steps. The owner also applies to SignPath; the workflow has a
  signing step that is skipped while its secrets are missing. (Replaces the Issue 7 "no SignPath".)
- **W5** the owner has no Windows machine yet: CI is the only Windows. No public release before the owner has tested
  on a real Windows desktop.
- **Finish line**: no tags, no releases, no merge to `main`. Merge only after macOS 0.9.0 has shipped.
- Agents may push `08/*` branches to the public repo. `cargo-xwin` + `llvm` are installed on the Mac.
- **Shortcuts**: on Windows/Linux, Mac `⌥⌘X` becomes plain `Alt+X`; Back/Forward become `Alt+←` / `Alt+→`.
- The owner asked for no further questions during the run: decide sensibly and write the decision in your report.
- **Gate 2** is approved provisionally by the orchestrator; the owner reviews the boards afterwards.

## Shared rules
- Read order: `CLAUDE.md`, `.claude/orchestrate.md`, this brief, your sections of `08-windows.md`.
- **Build every seam for Windows and Linux.** macOS behaviour must not change: every Mac snapshot, label and shortcut
  stays as it is.
- **Platform in the UI**: only `~/lib/platform.ts` (contract commit): `platform`, `isMac`, `isWindows`, `isLinux`,
  `byPlatform({ mac, windows, linux })`. No other file reads `navigator.userAgent`/`platform`. In dev builds
  `VITE_TW_PLATFORM=windows` forces the platform, so the Windows UI can be opened and snapshotted on a Mac:
  `VITE_TW_PLATFORM=windows TW_DEV_PORT=<port> scripts/dev.sh --screen 00B --snapshot …` (start Vite fresh; the
  variable is read when Vite starts). Custom schemes keep following the real webview, not the forced platform.
- **Platform in Rust**: `cfg` only at the owning seam (`tw_core::paths`, `tw_core::fsutil`, `tw_core::process`,
  `window.rs`, `snapshot.rs`, …). Paths that cross IPC or go to disk formats are project-relative with `/`.
- **Child processes**: every spawn goes through `tw_core::process` (owner: `engines`): no console window, dies with
  the app.
- **Check Windows from the Mac**: `cargo xwin clippy --target x86_64-pc-windows-msvc -p <crate> --all-targets -- -D
  warnings` with the env from `.claude/orchestrate.md`. It proves compilation, not behaviour.
- **Prove behaviour on CI**: push your branch. `.github/workflows/platform-check.yml` (owner: `build`) runs clippy +
  tests on Windows x64 for every push to `08/**`. Commit message flags: `[screens]` = snapshots of all deep links,
  `[arm]` = also ARM64, `[installer]` = NSIS build, `[skip ci]` = nothing. Batch your pushes: a Windows run takes
  long and runners are shared. Read results with `gh run list --branch 08/<slice>`, `gh run view <id> --log-failed`,
  `gh run download <id>`.
- `gh` is for reading runs and artifacts only. No releases, tags, PRs, issues, labels, secrets or settings.
- Demo data lives in `fixtures/demo` (`tw-demo`). Tests that need `/bin/sh` or Unix signals get a Windows twin when
  they prove product behaviour, else `#[cfg(unix)]` with a reason.
- No store migration is expected. If one is needed: `files` = `0012`, `services` = `0013` (check the current highest).
- IPC: register in `specta_builder()`, then `cargo bindings`; never hand-edit `bindings.ts`. Merge conflicts in it:
  regenerate.
- No `LATER(issue-8)` remains at the end; `LATER(issue-9)` is allowed for Linux-only work.
- Bindings, `Cargo.lock` and `i18n/en/*` are touched by several slices: small commits, merge the lead often.

### Shortcut table (Windows/Linux; Mac unchanged)
| Action | Mac | Windows/Linux |
|---|---|---|
| any `⌘X`, `⇧⌘X` | same | `Ctrl+X`, `Ctrl+Shift+X` |
| New Note, Sidebar, Inspector, Preview window, Shortcuts sheet | `⌥⌘N S I P K` | `Alt+N S I P K` |
| Headings 1–4 | `⌥⌘1–4` | `Alt+1–4` |
| Back / Forward | `⌘[` `⌘]` | `Alt+←` / `Alt+→` |
| Previous / next file | `⌃⌘←` `⌃⌘→` | `Alt+Shift+←` / `Alt+Shift+→` |
| Redo | `⇧⌘Z` | `Ctrl+Y` and `Ctrl+Shift+Z` |
| Full screen | system | `F11` |
| Move row, cite with page | `⌥↑↓`, `⌥↩` | `Alt+↑↓`, `Alt+Enter` |
| Next / previous paper | `⌃⇥` `⌃⇧⇥` | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
Never bind `Ctrl+Alt+<key>`; ignore every keydown with `getModifierState("AltGraph")` or Ctrl+Alt both down.

## Design (Paper file "Thesis App")
One design agent, in this order, in a new row below the latest boards on page "Consistency pass". Duplicate the
closest board. Same 1520×930 frame. Codes are proposals; check they are unused.
### Group A: frame
1. **16A Windows — Projects** (from 00B): traffic lights gone; Windows 11 caption buttons (46×32, minimize, maximize,
   close) flush in the top right corner; app menu button at the top left of the sidebar where the traffic lights sat;
   labels with Ctrl. Side frames: caption hover, pressed, close hover (`#C42B1C`), maximized (restore glyph), window
   inactive; sidebar collapsed (app menu button moves into the toolbar).
2. **16B Windows — Write** (from 03A): how the toolbar's trailing actions make room for the caption buttons.
3. **16C Windows — App menu open**: menu with File, Edit, View, Go, Window, Help; one submenu open; shortcuts
   right-aligned with Ctrl labels; Settings, Check for Updates, About and Exit placed as Windows users expect.
### Group B: around the frame
4. **16D Windows — Keyboard Shortcuts** (from 12A) with the labels of the table above; key caps with words.
5. **16E Windows — Onboarding first step** (from 11A): chrome only.
6. **16F Windows — New Project sheet** (from 00C): caption buttons above the dimmed window stay usable.
7. **16G Windows — small windows**: title bars of the preview, notes, About and Acknowledgements windows.

**Provisionally approved 2026-12-24 (orchestrator; the owner reviews later).** File "Thesis App"
(`01M6KMWEXRH83MJCS6E719RBDK`), page **"Full Design"** (the "Consistency pass" boards were moved there), row at
y 18400. Node = window (board in brackets; its side frames hold states and exact values: follow them). PNGs:
`madrid/.context/08/design/<code>.png`, `-board.png`, `-notes*.png`.
| Code | Title | Node (board) | Slice |
|---|---|---|---|
| 16A | Windows — Projects, caption + menu button states | a31ZS (a31ZR) | frame |
| 16B | Windows — Write (`--chrome-trailing` 154 px) | a32CI (a32CH) | frame |
| 16C | Windows — App menu open, all submenus | a32UA (a32RD) | frame |
| 16D | Windows — Keyboard Shortcuts (820 wide, one cap per shortcut) | a33CS (a33CR) | keyboard |
| 16E | Windows — Onboarding first step | a33V0 (a33UZ) | frame |
| 16F | Windows — New Project sheet | a33X0 (a33WZ) | frame |
| 16G | Windows — small windows | a349V (a347O) | frame |

Design decisions: F10 opens the app menu; submenus open after 120 ms hover; caption buttons come last in the Tab
order; caption close colour is the new token `--c-caption-close` (`#C42B1C`); Settings and Exit end the File menu,
Check for Updates and About end the Help menu; About has only a close button.

## Slices
Worktrees `.context/tmp/08-<slice>`, branches `08/<slice>`.

### build (wave 1)
Outcome: the workspace compiles, passes clippy and tests on `windows-latest` and `windows-11-arm`, and CI makes
snapshots of every deep link on Windows. Issue §1, §7.
- Owns: `.github/workflows/ci.yml`, `.github/workflows/platform-check.yml` (new), `crates/xtask/**` (except
  `icons.rs`, `release.rs`), `scripts/**`, `crates/app/src/{snapshot,devinput,cli,smoke,smoke_latex,smoke_write}.rs`,
  target-specific dependency tables, and the **minimal** compile/test fixes in all other crates (behaviour stays with
  the owning slice; leave a note in the report).
- Do first, and push early: `platform-check.yml` with the flags above (push trigger on `08/**`, `workflow_dispatch`,
  PR label `platform: Windows`), then make it green.
- `cargo xtask fetch-pdfium [--target …]` (Mac arm64/x64/universal, win-x64, win-arm64, linux; pinned sha256 of the
  same PDFium version; the shell script becomes a thin wrapper), `cargo xtask snap` (deep links → PNG on every OS, no
  bash needed), `cargo xtask dev-components` or a cross-platform path that gives CI the Typst engine + fonts, so
  previews render in the Windows snapshots.
- `--snapshot` on Windows via WebView2 `CapturePreview`, laid out at 1520×930 CSS px. `devinput.rs`: Windows path or a
  documented JS fallback. `--smoke` (Typst) and the kill loop run on Windows CI.
- `ci.yml` gets Windows x64 (and ARM64 when stable) jobs under the existing `changes`/`ci-summary` rules.

### keyboard (wave 1)
Outcome: every shortcut and every label is right on Windows; nothing changes on the Mac. Issue §2 "Shortcuts" and
"Copy that says Mac".
- Owns: `ui/src/shell/{keyboardMap,actions}.ts`, `KeyboardShortcutsSheet.*`, `ui/src/components/Kbd.*`,
  `ui/src/i18n/**` (platform variants), every hard-coded glyph and "Mac/Finder/Keychain/Trash" string in `ui/src`,
  key handlers in features (`metaKey`, CodeMirror keymaps).
- One formatter `shortcutLabel()`; a test fails when a UI string outside it contains `⌘ ⌥ ⇧ ⌃`. Platform words: "this
  PC" / "this computer", "Explorer" / "file manager", "Recycle Bin" / "Trash", "Windows Credential Manager" /
  "keyring". Mac strings stay byte-identical (snapshot test over the string table).
- AltGr tests for `@ { } [ ] \ | ~ €` in editor, notes, search field and a sheet. Quick Look rows hidden off the Mac.

### webview (wave 1)
Outcome: the UI behaves the same in WebView2. Issue §3.
- Owns: new `ui/src/ipc/scheme.ts` (`schemeUrl(scheme, path)`, used by the four current sites), CSP in
  `crates/app/tauri.conf.json` (`security` block only), `ui/src/design/{tokens,base,typography}.css` and `zoom.ts`,
  wheel/pinch code in `features/reader/PdfView.tsx` and `features/preview`, `HighlightsView` drag, `DropZone`,
  context menu + devtools in release.
- Verified fact: only `HighlightsView.tsx` is a real HTML5 drag; the rest already uses pointer events. Convert that one
  and keep OS file drops on Tauri's event.

### files (wave 2)
Outcome: files stay safe and identical between Mac and Windows. Issue §4 "Paths & names", "Atomic writes", "Line
endings", "Case-insensitivity", file watching.
- Owns: `crates/core/src/{fsutil.rs,project/**}`, `crates/store/src/watch.rs`, `crates/vcs/**`,
  `crates/app/src/services/{files,write/**,projects,adopt,import}.rs`, slug/file-name code in `crates/templates`.
- Tests: reserved names, retry on a locked file (Windows CI), CRLF round trip with UTF-16 offsets, `.gitattributes` in
  new projects, two-step case rename, a repo round trip Mac-style ↔ Windows-style with an empty diff, paths over 260
  characters, watcher overflow → rescan, kill loop.

### services (wave 2)
Outcome: every OS service has a Windows version. Issue §4 table except files and child processes, §6 "Single instance".
- Owns: `crates/core/src/paths.rs`, `crates/github/**` (credentials), `crates/library` Zotero detection,
  `crates/app/src/{logging,crash,notify,app_icon,migrate_legacy}.rs`, `crates/app/src/commands/{about,github,perf,
  files,projects}.rs`, single-instance plugin, cloud-folder warning (OneDrive, Dropbox, Google Drive; reuse an existing
  banner or sheet component).
- `%LOCALAPPDATA%` data, credential blob limit (2560 bytes, split if needed), clipboard for the device code on all
  systems, reveal, Recycle Bin, Zotero `prefs.js`, bug-report OS string, process memory in the Perf HUD.

### engines (wave 2)
Outcome: Typst and LaTeX compile on Windows and stop with the app. Issue §5 and §4 "Child processes".
- Owns: new `crates/core/src/process.rs`, `crates/{engine-host,typst-engine,latex-host,latex-tools,components}/**`,
  `components/**`, `.github/workflows/release-components.yml`, `crates/app/src/services/latex*.rs`.
- Job Object + `CREATE_NO_WINDOW`, `.exe` lookup, `;` in PATH, `bin/windows`, bundled Perl for tlmgr/latexdiff, MiKTeX
  and TeX Live detection, Windows TeX pack from TinyTeX, engine for both Windows targets, manifest targets with a clear
  "not available" state, LaTeX smoke on Windows CI. The components workflow is changed but never run with publish.

### frame (wave 3, needs approved boards)
Outcome: window buttons, Snap Layouts and the app menu, as in 16A–16G. Issue §2 first three points.
- Owns: `crates/app/src/{window,menu}.rs`, `crates/app/capabilities/**`, window blocks of `tauri.conf.json` (platform
  files `tauri.windows.conf.json`, `tauri.linux.conf.json`), `ui/src/shell/{App,Sidebar,Toolbar,Window}.*`, new
  `ui/src/shell/{CaptionButtons,AppMenu}.*`, chrome of preview/notes/about/onboarding windows.
- One menu structure as data in `menu.rs`: the Mac builds the native menu from it, the UI gets it over IPC. No second
  list. Window buttons over an open sheet keep working.

### installer (wave 3)
Outcome: CI builds a per-user NSIS installer that installs, updates and uninstalls cleanly; the release is prepared.
Issue §6, §6.1.
- Owns: `bundle` block + `tauri.windows.conf.json` bundle part, NSIS templates/hooks, `crates/xtask/src/{icons,
  release}.rs`, `crates/app/icons/**`, `.github/workflows/release-app.yml`, `services/updater.rs`, README,
  `CONTRIBUTING.md`, `docs/user/**`, `.github/ISSUE_TEMPLATE/bug_report.yml`, `.github/release-notes-windows.md`, new
  `docs/plan/08-launch-checklist.md` (SignPath application text, test releases, auto-update test, public release,
  announcement). The website and ROADMAP keep saying "coming" until the release.
- CI proof: silent install as a normal user, `--smoke` from the installed folder, silent uninstall keeps projects.

### integrate (wave 4)
Outcome: everything works together. Issue §8 and the acceptance list.
- Compare every Windows CI snapshot with the Mac one, fix differences, measure budgets on CI, run the Mac ↔ Windows
  project round trip, remove `LATER(issue-8)`, update `CLAUDE.md` and the overview (§3 platforms, §5.1 paths).
