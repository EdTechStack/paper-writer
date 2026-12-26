# Issue 8: Windows

> Read `00-overview.md` first. Requires Issue 7 (open source + first macOS release) merged: the repo is public, so
> GitHub's Windows runners are free, and the release pipeline (`release-app.yml` matrix, updater, `latest.json`,
> README, Discussions) exists. Added 2026-12-05 (owner). Replaces the postponed "Windows readiness" (old Issue 5
> §8). Issue 9 (Linux) follows and reuses the cross-platform groundwork built here, so build every seam for
> "Windows **and** Linux", not "Windows only". This issue ends with a public Windows release (§6.1).
> Design first: the Windows window chrome and menus go to Paper and get the owner's approval before code (§9).

## Goal (plain words)
A student on a Windows 11 laptop downloads Paper Writer, installs it without admin rights, and gets the same app
as on a Mac: same look, same speed budgets, Typst and LaTeX, library, reader, notes, history, GitHub backup, export,
auto-updates. Only the things Windows users expect to be different are different: window buttons top right,
**Ctrl** instead of ⌘, "Show in Explorer", Recycle Bin, Windows Credential Manager, an installer.

## Owner decisions to confirm at gate 1 (recommendation first)
| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| W1 | How should it look? | **Same design**, with Windows window controls (minimize / maximize / close, top right, Windows 11 style incl. Snap Layouts on hover) and an app menu button instead of the Mac menu bar. | Like Notion, Linear, Figma. Rejected: a full Windows (Fluent) redesign: doubles every design and review. |
| W2 | Which Windows? | **Windows 11** (x64 and ARM64). Windows 10 22H2 "best effort" (it works if WebView2 is installed; no promises). | Windows 10 support ended Oct 2025; WebView2 ships with Windows 11. |
| W3 | Installer | **NSIS per-user installer** (`.exe`, no admin, installs to `%LOCALAPPDATA%\Programs`), auto-updates via the Tauri updater. No MSI, no Microsoft Store in this issue. | Students often have no admin rights on university laptops. |
| W4 | Code signing | **SignPath Foundation** (free for open source; applied for in Issue 7 R4). If not approved yet: ship unsigned with the "Windows protected your PC" → *More info* → *Run anyway* steps in README, and sign later. | Paid certificates cost ~€200–400/year; Microsoft's Artifact Signing is not open to individuals in the EU (Dec 2026). |
| W5 | How do agents and the owner test? | Agents: GitHub Actions Windows runners (free since the repo is public) build, test, run `--smoke` and take snapshots of every deep link (artifacts the agents download and compare). Owner: a Windows 11 ARM VM on the Mac (Parallels or UTM) or any Windows PC for the gate-3 review. | Agents work on Macs; CI is their Windows. The owner judges feel on a real Windows desktop. |

---

## 1. Build & CI (do first; everything else depends on it)
- [ ] `ci.yml` becomes a matrix: `macos-latest`, `windows-latest` (x64) and `windows-11-arm` (ARM64, if the
      runner image exists at implementation time; else cross-compile ARM64 and test only x64). Keep the Issue 6 §0.1 / Issue 7 §3.4 rules (non-draft PRs,
      docs-only skip, `ci-summary` required check). Each runs fmt
      (once), clippy, `cargo test --workspace`, UI checks (once), a release build, `--smoke` (Typst + LaTeX).
- [ ] New workflow `platform-check.yml` (manual + PR label `windows`): builds a debug app, runs
      `scripts/snap.ps1` (or the same Rust-driven runner) over every deep link, uploads
      `screens-windows-<arch>.zip` + logs. Agents fetch it with `gh run download` and compare against the macOS
      snapshot of the same code (layout must match; font rasterization may differ).
- [ ] `scripts/*.sh` that agents/CI need on Windows get a cross-platform path: either Rust `xtask` commands
      (`cargo xtask snap`, `cargo xtask fetch-pdfium`, `cargo xtask build-dev-components`) or PowerShell twins.
      Prefer `xtask` (one implementation, all three OSes).
- [ ] Release profile verified on Windows (LTO, strip), binary size reported.

## 2. Window chrome, menus, keyboard (needs Paper approval, §9)
- [ ] Main, preview and notes windows: frameless with our own caption buttons at the top right of the toolbar row
      (Windows 11 sizes 46×32, hover/pressed colours, close hover red `#C42B1C`), double-click on the toolbar
      maximizes, drag regions on the toolbar background (`data-tauri-drag-region`), Windows 11 rounded corners
      and shadow kept (DWM). **Snap Layouts** on hovering maximize via a native hit-test overlay (community
      plugin `tauri-plugin-frame` `snap_overlay`, or own `WM_NCHITTEST` → `HTMAXBUTTON` handling; pick one and
      document it). Win+arrow snapping, Aero Shake, keyboard Alt+Space menu keep working.
- [ ] The Mac traffic-light space at the top left of the sidebar collapses on Windows (layout token
      `--chrome-leading`), so nothing looks like it is missing.
- [ ] Menus: macOS has a global menu bar (`crates/app/src/menu.rs`). On Windows every menu item stays reachable
      through (a) its keyboard shortcut, (b) ⌘K / Ctrl+K, and (c) an **app menu button** (design in Paper) that
      opens a `MenuPopover` with the same structure (File, Edit, View, Project, Window, Help) generated from the
      same action registry (`registerAction` ids). No second hand-written menu.
- [ ] Shortcuts: ⌘ → **Ctrl**, ⌥ → **Alt**, ⌃ → stays Ctrl only where no clash; every shortcut is re-checked:
  - [ ] **AltGr = Ctrl+Alt on Windows.** German/European layouts type `@ { } [ ] \ | ~ €` with AltGr. No
        shortcut may use Ctrl+Alt+<key> on Windows/Linux, and keydown handlers must ignore events with
        `getModifierState("AltGraph")`. Test: typing `\cite{key}`, `@`, `[`, `]`, `|` on a German layout in the
        editor, notes, search and sheets inserts the characters and fires no shortcut. (Critical for LaTeX.)
  - [ ] Windows conventions: Ctrl+Y redo (as well as Ctrl+Shift+Z), Alt+F4 quit, F11 full screen, Ctrl+, settings.
        Shortcuts that clash with Windows/WebView2 defaults (Ctrl+P print, Ctrl+F find, Ctrl+R reload, F5,
        Ctrl+Shift+I devtools in release) are overridden or reassigned on purpose, listed in the PR.
  - [ ] All shortcut labels (`Kbd`, tooltips, menus, the Keyboard Shortcuts sheet, ~311 `⌘` strings in the UI)
        come from one formatter (`~/shell/keyboardMap.ts`): Mac shows `⇧⌘K`, Windows/Linux show `Ctrl+Shift+K`.
        A test fails if a UI string hard-codes a Mac glyph outside the formatter.
- [ ] Copy that says "Mac" ("PDF not on this Mac", "only on this Mac", "This Mac" in sync conflicts) uses a
      platform word: "this PC" on Windows, "this computer" on Linux (`t()` keys with a platform variant).

## 3. Webview (WebView2 / Chromium) differences
- [ ] Custom URI schemes become `http://<scheme>.localhost/…` on Windows. Today four UI files detect Windows on
      their own (`write/session.ts`, `reader/geometry.ts`, `folder/model.ts`, project thumbs); consolidate into one
      `schemeUrl(scheme, path)` helper in `~/ipc`. Add the missing `http://twpreview.localhost` (and any other
      missing `*.localhost` origin) to the CSP in `tauri.conf.json`.
- [ ] Scrollbars: Chromium shows classic scrollbars; style them as thin overlay scrollbars that match macOS
      behaviour (visible while scrolling/hovering) in `design/`, tokens only.
- [ ] Fonts: DM Sans, Geist Mono, JetBrains Mono, Libertinus are bundled, so text matches. Check weights 510/590
      (variable font) render, check emoji/symbol fallbacks (`⌘` never appears on Windows now), and check that
      `-webkit-font-smoothing` assumptions do not make text look thin under ClearType.
- [ ] `backdrop-filter` glass, CSS `zoom` (UI zoom), Motion springs, `content-visibility`: verify; tune only via
      tokens if Chromium renders differently.
- [ ] **Drag & drop**: with Tauri's `dragDropEnabled: true`, WebView2 disables HTML5 drag-and-drop inside the
      page. Audit the ~15 HTML5 DnD uses (`draggable`/`dataTransfer`); move internal drags to pointer events (the
      motion system's drag rules already require pointer capture) and keep OS file drops (PDFs into the Library,
      01B) on Tauri's drop event.
- [ ] Fractional scaling (125 %, 150 %): PDF tiles (`twpdf` scale = zoom × devicePixelRatio), preview PNGs,
      1 px/0.5 px hairlines (`.5px` borders may vanish at 125 %: use device-pixel-aware hairlines), crisp icons.
- [ ] Touchpad pinch zoom and precision-touchpad scrolling in Reader and Preview (Chromium sends ctrl+wheel for
      pinch); smooth, no stuck zoom.
- [ ] Devtools and context menu ("Back / Reload / Inspect") disabled in release builds.

## 4. Platform services (Rust)
| Concern | macOS today | Windows |
|---|---|---|
| App data | `~/Library/Application Support/Paper Writer` | `%LOCALAPPDATA%\io.github.edtechstack.paperwriter` (not Roaming: components are large and machine-specific; not `Paper Writer`: the installer puts the app there) |
| Logs | `~/Library/Logs/Paper Writer` | `%LOCALAPPDATA%\io.github.edtechstack.paperwriter\logs` |
| Default projects folder | `~/Thesis` | `%USERPROFILE%\Thesis`; **warn** when a project lives inside OneDrive/Dropbox/Google Drive (git + live sync corrupts repos; OneDrive often redirects Documents) |
| Secrets | Keychain | Windows Credential Manager (`keyring` `windows-native`, already enabled); verify token + refresh token + expiry fit the 2560-byte blob limit |
| Reveal | Finder | `tauri-plugin-opener` reveal → Explorer with the file selected |
| Quick Look | `qlmanage -p` | not available: the menu item is hidden; "Open with default app" stays |
| Trash | macOS Trash | Recycle Bin (`trash` crate; verify) |
| Zotero | `~/Zotero/zotero.sqlite` | `%USERPROFILE%\Zotero\zotero.sqlite` + the path from Zotero's `prefs.js` (data dir can be moved) |
| Child processes | engine, TeX, `git` helpers | spawned with `CREATE_NO_WINDOW` (no console flashes), in a **Job Object** so they die with the app; Ctrl+C-safe shutdown |
| PDFium | `libpdfium.dylib` in Frameworks | `pdfium.dll` next to the exe (bblanchon win-x64 / win-arm64), `scripts/fetch-pdfium` per target |
| File watching | FSEvents | ReadDirectoryChangesW (`notify`); buffer overflow on mass changes → full rescan, tested |
- [ ] `crates/core/src/paths.rs` owns all of the above; no other crate builds platform paths.
- [ ] **Paths & names**: project-relative paths stay `/` everywhere in IPC and on disk formats (overview §6.1);
      conversion only at the filesystem boundary (`fsutil`). Slugs/filenames avoid Windows-reserved names
      (`CON PRN AUX NUL COM1–9 LPT1–9`, also with extensions, e.g. `aux.tex`), forbidden characters `<>:"\|?*`,
      trailing dots/spaces. App manifest `longPathAware` + git `core.longpaths = true` for paths > 260 chars.
- [ ] **Atomic writes**: replacing a file that another process (antivirus, indexer, OneDrive, Zotero) has open
      fails on Windows. `fsutil::atomic_write` retries with backoff (`ReplaceFileW` semantics) and surfaces a
      clear error after ~2 s; the crash journal must never lose text (rerun the kill-loop test on Windows).
- [ ] **Line endings**: files are LF on disk on every OS. New projects get `.gitattributes` (`* text=auto eol=lf`,
      `*.pdf binary`, images binary). Existing CRLF files (adopted projects) keep CRLF on save; the document store
      converts at load/save so UTF-16 offsets between editor, engine and SyncTeX stay correct. A Mac and a
      Windows machine syncing the same project produce no whole-file diffs (test in CI with a repo round trip).
- [ ] **Case-insensitivity**: renaming `Chapter.tex` → `chapter.tex` works (two-step rename); include paths and
      cite keys compare as today.

## 5. Engines & components on Windows
- [ ] Typst engine component built for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`
      (`release-components.yml` matrix); `tw-typst-engine.exe`; stdin/stdout in binary mode; spawned per §4.
- [ ] TeX component (Issue 6) for Windows (TinyTeX Windows build: x64; ARM64 runs the x64 binaries under
      emulation unless native ones exist; measure and document). `tlmgr` uses the bundled Perl. Own-installation
      detection also finds MiKTeX (`%LOCALAPPDATA%\Programs\MiKTeX`, `%ProgramFiles%\MiKTeX`) and TeX Live
      (`C:\texlive\<year>\bin\windows`).
- [ ] Windows Defender scans every file TeX opens and slows compiles; measure the §9 LaTeX budget on Windows and
      document the result (excluding folders from Defender is the user's choice, never done by the app).
- [ ] Components manifest selects the right target triple; a missing target shows "Not available for Windows on
      ARM yet" instead of failing.

## 6. Packaging & updates
- [ ] NSIS per-user installer (W3): Start menu entry, uninstaller (keeps projects; asks whether to remove app
      data), no file associations (projects open from inside the app), WebView2 bootstrapper for Windows 10.
- [ ] Icons: `.ico` (16–256) generated by `cargo xtask icons` from the current icon source (the icon redesign is
      later, Issue 7 §1); taskbar, Alt+Tab, installer, title in Task Manager.
- [ ] Tauri updater for NSIS: `latest.json` gains `windows-x86_64` / `windows-aarch64`; update installs quietly
      and restarts on the user's "Restart to update".
- [ ] Single instance: opening the app twice focuses the running window (`tauri-plugin-single-instance`).
- [ ] Release build size reported (installer budget: ≤ 20 MB).

### 6.1 Public Windows release
- [ ] `release-app.yml` matrix gains Windows x64 (+ ARM64) rows: NSIS installers, SignPath signing (W4), updater
      artifacts, `latest.json` entries, `SHA256SUMS` + attestations, release notes with the Windows first-start
      steps.
- [ ] README "Download" gets the Windows button and steps; `CONTRIBUTING.md` gets Windows dev setup; user docs get
      Windows troubleshooting (SmartScreen, logs location); `bug_report.yml` OS list includes Windows.
- [ ] Release + announcement in Discussions › Announcements ("Paper Writer for Windows").

## 7. Snapshot & test tooling on Windows
- [ ] `--snapshot <png>` on Windows via WebView2 `CapturePreview` (the macOS path is `crates/app/src/snapshot.rs`
      with `WKWebView`); same 1520×930 CSS px page.
- [ ] `devinput.rs` (synthetic input for perf scripts) gets a Windows path or the perf scripts fall back to
      JS-dispatched events; the Perf HUD works.
- [ ] `--smoke` and the kill-loop test (`scripts/kill-loop`) run on Windows in CI.

## 8. Performance (overview §9 budgets on Windows)
Measure on the CI runner and on the owner's Windows VM/PC: cold launch, keystroke → paint, keystroke → Typst
preview, LaTeX pause → preview, ⌘K/Ctrl+K latency, library scroll 10k rows, reader page visible, idle CPU 0 %,
idle memory. Report numbers in the PR; any budget missed gets a cause + fix or an owner-approved exception.

## 9. Design in Paper (gate 2, before UI code)
Artboards (Windows variants, same 1520×930 frame): 00B Projects and 03A Write with Windows caption buttons and the
app menu button; the app menu open; the Keyboard Shortcuts sheet with Ctrl labels; 11A onboarding first step
(chrome only); a sheet (00C) to check the chrome around modals. Everything else reuses the macOS artboards.

## Acceptance criteria
- [ ] Owner approved plan (gate 1), Paper designs (gate 2), and the app on a real Windows 11 desktop (gate 3).
- [ ] CI green on macOS + Windows x64 (+ ARM64 if runners exist); `platform-check.yml` snapshots of every deep
      link reviewed, differences listed.
- [ ] Fresh Windows 11 user without admin rights: install → onboarding → GitHub connect → Typst project and LaTeX
      project → write with live preview → import PDFs (drop + Zotero) → read/highlight → notes → milestone →
      backup → export PDF/A → auto-update from a previous test build.
- [ ] A project created on Windows opens on the Mac via GitHub (and back) with no line-ending or path diffs.
- [ ] German keyboard: every AltGr character types in every text field; every shortcut in the sheet works.
- [ ] Budgets measured (§8); no `LATER(issue-8)` markers left (e.g. the GitHub device-code clipboard copy in
      `commands/github.rs` works on Windows and Linux).
- [ ] Windows release published from one tag (§6.1); auto-update between two Windows test releases works.

## Non-goals
Microsoft Store/MSIX, MSI, Windows on ARM performance tuning beyond "works", Windows dark mode (light only, like
macOS), Fluent redesign, touch/pen-first UI, paid code signing (W4), Linux (Issue 9).
