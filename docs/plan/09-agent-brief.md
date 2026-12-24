# Issue 9: agent brief

Issue file: `docs/plan/09-linux.md`. Status: `docs/plan/09-status.md`. Lead branch: see `09-status.md` (pushed as
`09/lead`; it is based on the finished Issue 8 branch, not on `main`).

## Goal
Paper Writer runs on Linux (x86_64 and aarch64; GNOME and KDE; Wayland and X11) with the same design as on Mac and
Windows. Only the window buttons, wording, system services and packages differ. The run ends with a **reviewed build
and AppImage, `.deb` and `.rpm` artifacts from CI**; test releases, the public release and the announcement follow
later with the owner, from a checklist.

## Owner decisions (2026-12-24, gate 1)
- **L1** AppImage + `.deb` + `.rpm`. **All three update in place** (`tauri-plugin-updater` installs deb and rpm with
  the system's password prompt, `pkexec`). This replaces "deb/rpm users see Download" in the issue file.
- **L2** Built on Ubuntu 22.04 (glibc and WebKitGTK baseline). Tested on Ubuntu 24.04, Ubuntu 26.04 and current Fedora,
  x86_64 and aarch64. Debian 12+ should work.
- **L3** Window buttons follow the desktop's own layout (`gtk-decoration-layout`): GNOME shows only close, KDE all three;
  left or right side as set there.
- **L4** No keyring: GitHub sign-in works for this session, a quiet notice says it is not remembered and how to fix it.
  A token is never written to a plain file.
- **L5** Tests run in CI (x86_64, aarch64) and in a local Docker box on the Mac (aarch64). The owner reviews later in a
  Linux VM.
- **Finish line**: no tags, no releases, no merge to `main`. Agents may push `09/*` branches to the public repo.
- **Paper**: three small boards (window buttons, "no keyring" notice, "safe graphics" switch); the owner approves them.

## Shared rules
- Read order: `CLAUDE.md`, `.claude/orchestrate.md`, this brief, your sections of `09-linux.md`.
- **Mac and Windows behaviour must not change.** Their labels, shortcuts and pictures stay as they are.
- Issue 8 built the seams; extend them, never add a second one: UI `~/lib/platform.ts` (`isLinux`, `byPlatform`;
  `VITE_TW_PLATFORM=linux` forces Linux in dev builds), `ui/src/ipc/scheme.ts`, `shortcutLabel()` in
  `~/shell/keyboardMap.ts`; Rust `tw_core::paths`, `tw_core::fsutil`, `tw_core::process` (every spawn),
  `crates/app/src/{window,menu,snapshot,single_instance,app_icon}.rs`; `cargo xtask fetch-pdfium | snap`;
  `platform-check.yml`; `scripts/screens/artboards.tsv`. `cfg` only at the owning seam.
- **Linux on the Mac: `scripts/linux.sh <command>`** runs it for your worktree in an Ubuntu 24.04 box (Docker, aarch64);
  `scripts/linux.sh --gui <command>` adds a virtual X11 screen, a window manager and D-Bus. Target folder, `vendor/`,
  `components/dist`, `ui/node_modules` and `ui/dist` are separate Linux volumes: fill them inside the box
  (`scripts/linux.sh pnpm -C ui install --frozen-lockfile`, `scripts/linux.sh cargo xtask fetch-pdfium`). The box has
  about 7 GB of memory for everybody: build only the crates you need (`-p`), and never two Linux builds at once. If a
  compiler is killed, retry with `TW_LINUX_JOBS=2`. Never stop, prune or remove other Docker containers, images or
  volumes: the owner's own projects run there. The box is no proof for GPU, real Wayland desktops or speed.
- Missing something in the box? Slice `build` owns `scripts/linux/Dockerfile`; note it in your report, or work around it
  with a throwaway command.
- **Prove behaviour on CI**: push your branch. `platform-check.yml` (owner: `build`) runs Linux clippy + tests + smoke for
  every push to `09/**`. Flags in the head commit message: `[screens]` = pictures of all deep links, `[arm]` = also
  aarch64, `[packages]` = AppImage/deb/rpm, `[windows]` = the Issue 8 Windows jobs as well, `[skip ci]` = nothing. Batch
  your pushes. Read results with `gh run list --branch 09/<slice>`, `gh run view <id> --log-failed`, `gh run download <id>`.
- `gh` is for reading runs and artifacts only. No releases, tags, PRs, issues, labels, secrets or settings.
- IPC: register in `specta_builder()`, then `cargo bindings`; never hand-edit `bindings.ts`. Merge conflicts in it:
  regenerate. No store migration is expected in this issue.
- Demo data lives in `fixtures/demo` (`tw-demo`). New words go through `t()` with a `linux` variant; say "this computer",
  "file manager", "Trash", "keyring".
- No `LATER(issue-9)` remains at the end of the run.
- `Cargo.lock`, bindings and `i18n/en/*` are touched by several slices: small commits, merge the lead often.
- A fix for GitHub sign-in in the Mac Keychain (`fix/keychain-prompts`) is under way on `crates/github/src/{token,service}.rs`,
  `commands/github.rs`, `settings/panes/Account.tsx` and `features/sync`. Keep edits there small and local.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, in this order, in a new row below the Issue 8 row (y 18400). Duplicate the closest board, same
1520×930 frame. Codes are proposals; check they are unused.
1. **17B Linux — No keyring** (from the Settings › Account board, 10A family): GitHub connected, a quiet notice: sign-in is
   not remembered after quitting, because this computer has no keyring; how to fix it (install GNOME Keyring or KWallet,
   then sign in again). Side frames: the same notice where sign-in happens (Connect GitHub sheet / onboarding step).
   No alarm colours; writing is never blocked.
2. **17C Linux — Safe graphics** (from the Settings › General board): one switch "Use safe graphics mode" with one plain
   line of help ("Turn this on if the window stays blank or flickers. Takes effect after a restart.") and a Restart button
   once it was changed. Side frame: the text when the app turned it on by itself.
3. **17A Linux — Window buttons** (from 16A and 16B): GNOME: only close, right; KDE: minimize, maximize, close, right;
   layout on the left (elementary, custom): where the buttons go next to the app menu button, sidebar open and
   collapsed. Reuse the Issue 8 buttons and states; change only what a Linux desktop needs (shape, size, hover, close
   colour), window corners and the 1 px window edge when the compositor draws none. Exact widths of `--chrome-trailing`
   and `--chrome-leading` for one, two and three buttons.

**Approved by the owner 2026-12-24** (gate 2). File `01M6KMWEXRH83MJCS6E719RBDK`, page "Full Design", row at y 19640. Side
frames on each board hold the states and exact values: follow them. PNGs:
`/Users/juliusluckefahr/conductor/workspaces/paper-writer/richmond/.context/09/design/<code>.png`, `-board.png`, `-notes<n>.png`.
| Code | Title | Window (board) | Slice | Deep links |
|---|---|---|---|---|
| 17A | Linux — Window buttons | a35SF (a35M1) | frame | `17A`, `17A-kde`, `17A-left`, `17A-left-collapsed`, `17A-split` |
| 17B | Linux — No keyring | a34MK (a34MJ) | services | `17B`, `17B-backup`, `17B-onboarding` |
| 17C | Linux — Safe graphics | a34YO (a34YN) | webview | `17C`, `17C-changed`, `17C-auto` |

Decisions: the close button is grey on every Linux desktop (`--c-caption-close` stays Windows only). Once a keyring is
there (or unlocked), the app stores the sign-in it already has: the card's button is **Try again** and never sends the student
back to GitHub. "How to install" opens a new user guide page, `docs/user/linux-keyring.md` (owner: `packages`). Free toolbar
width for 1 / 2 / 3 buttons: 64 / 98 / 132 px from the window edge, 56 / 90 / 124 px from the content edge (the Issue 8
token counts from there).

## Slices
Worktrees `.context/tmp/09-<slice>`, branches `09/<slice>`.

### build (wave 1)
Outcome: the workspace compiles, passes clippy and tests on Linux x86_64 and aarch64, the app starts there, and CI makes
pictures of every deep link. Issue §1.
- Owns: `.github/workflows/{ci,platform-check}.yml`, `crates/xtask/**` (except `icons.rs`, `release.rs`), `scripts/**`,
  `crates/app/src/{snapshot,devinput,cli,smoke,smoke_latex,smoke_write}.rs`, Linux dependency tables in `Cargo.toml`
  files, and the **minimal** compile/test fixes in all other crates (behaviour stays with the owning slice; note them).
- First, and push early: Linux jobs in `platform-check.yml` for `09/**` (`ubuntu-22.04`, with `[arm]` also
  `ubuntu-22.04-arm`) with the flags above; the Windows jobs keep working for `08/**` and run on `09/**` only with
  `[windows]`. Then make it green.
- `--snapshot` on Linux: WebKitGTK `snapshot` (webkit2gtk crate, the version Tauri uses) → PNG, laid out at 1520×930 CSS
  px, under Xvfb. `cargo xtask snap --all --bundled` works in the box and in CI. `--smoke` runs under Xvfb.
- `ci.yml` gets a Linux job under the existing `changes`/`ci-summary` rules.

### services (wave 1)
Outcome: every system service works on Linux and says so when one is missing. Issue §4 (without child processes), §2
"Single instance".
- Owns: `crates/core/src/{paths.rs,fsutil.rs,project/**}`, `crates/store/src/watch.rs`, `crates/github/**`,
  `crates/library` Zotero detection, `crates/app/src/{logging,crash,notify,app_icon,migrate_legacy,single_instance}.rs`,
  `crates/app/src/commands/{about,github,perf,files,projects}.rs`, `crates/app/src/services/{files,projects,adopt,import,
  overleaf/**}.rs`, the `keyring` line in the root `Cargo.toml`, `ui/src/features/settings/panes/Account.tsx` and
  `ui/src/features/sync` (notice only).
- XDG folders (data, config, cache, state/logs) with the env overrides; relative values in them are ignored, as the XDG
  spec says. `keyring` with a Secret Service backend that needs no extra system library (pure Rust D-Bus + crypto).
  One place decides "keyring available"; GitHub and Overleaf tokens both use it; session-only otherwise (L4).
- Clipboard for the device code without helper programs (reuse what the app or Tauri already has; else the Tauri
  clipboard plugin). Reveal through `FileManager1.ShowItems` with `xdg-open` as fallback (check what
  `tauri-plugin-opener` does already), Trash, app icon, notifications, Zotero incl. Flatpak and Snap data folders, cloud
  folder warning (Dropbox, Nextcloud, Insync), process memory in the Perf HUD.
- File name case: `\include{Chapter1}` with `chapter1.tex` on disk (also images, `.bib`, `#include`) offers a quick fix
  through the existing problems UI. inotify watch limit reached → polling and a clear note.
- The notice UI follows board 17B when it is approved; until then build the backend state and the wiring.

### engines (wave 1)
Outcome: Typst and LaTeX compile on Linux and stop with the app. Issue §5 and §4 "Child processes".
- Owns: `crates/core/src/process.rs`, `crates/{engine-host,typst-engine,latex-host,latex-tools,components}/**`,
  `components/**`, `.github/workflows/release-components.yml`, `crates/app/src/services/latex*.rs`.
- `PR_SET_PDEATHSIG` + process group (mind that the signal follows the parent **thread**), Typst engine for both Linux
  targets on the 22.04 baseline, TeX pack for x86_64 and aarch64 (`pack-tex.sh`; if TinyTeX has no aarch64 archive,
  install from the TeX Live network installer), `tlmgr` with the system's Perl and a clear message without it, detection of
  `/usr/local/texlive/<year>/bin/<arch>` and distribution TeX in `/usr/bin` (its `tlmgr` cannot install: show the
  distribution's package name, apt and dnf). Components go to the XDG data folder. The app's own library path (AppImage
  sets `LD_LIBRARY_PATH` and more) must never reach TeX, git or a browser. The workflow is changed but never run with
  publish.

### webview (wave 1)
Outcome: the UI looks and behaves the same in WebKitGTK, and a blank window fixes itself. Issue §3.
- Owns: `ui/src/design/{tokens,base,typography}.css`, `ui/src/design/zoom.ts`, wheel/pinch code in `features/reader` and
  `features/preview`, `ui/src/ipc/scheme.ts`, `security` block of `tauri.conf.json`, `crates/app/src/schemes.rs`, new
  `crates/app/src/graphics.rs`, `ui/src/features/settings/panes/General.tsx` (the switch).
- `graphics.rs`, called before the webview starts: detect the known bad cases (NVIDIA driver, virtual machines without a
  usable GPU, a last start that never painted), set `WEBKIT_DISABLE_DMABUF_RENDERER=1`, and only as last resort
  `WEBKIT_DISABLE_COMPOSITING_MODE=1`; never override a value the user has set; log the choice. The setting is stored in the
  app settings. The switch follows board 17C when it is approved; until then use the pane's existing row component.
- `backdrop-filter`, CSS `zoom`, `content-visibility`, springs, `img.decode()`, fonts (DM Sans 510/590), overlay
  scrollbars, drag and drop, context menu, selection, IME, spelling marks. A feature that is missing or slow falls back
  through tokens (solid glass, as for reduced transparency), not through per-component code.
- Needs slice `build` for pictures: merge `09/build` when it has them.

### frame (wave 2, needs approved boards)
Outcome: window buttons, app menu, dragging and resizing feel right on GNOME and KDE, as in 17A. Issue §2.
- Owns: `crates/app/src/{window,menu,caption}.rs`, `crates/app/capabilities/**`, window blocks of `tauri.linux.conf.json`,
  `ui/src/shell/{App,Sidebar,Toolbar,Window}.*`, `ui/src/shell/{CaptionButtons,AppMenu}.*`, title bars of the small windows.
- Button layout from the GTK setting, live when it changes. Drag, double click (follow the desktop's setting), right
  click, resize at every edge and corner on Wayland and X11, tiling, window corners/edge, focus state. On Wayland the
  preview and notes windows restore only their size. Fractional scaling. No global menu bar.

### packages (wave 2)
Outcome: CI builds AppImage, `.deb` and `.rpm` that install, start, update and uninstall cleanly; the release is
prepared. Issue §6, §2 "Desktop entry".
- Owns: `bundle` block + `tauri.linux.conf.json` bundle part, `crates/xtask/src/{icons,release}.rs`, `crates/app/icons/**`,
  desktop entry and AppStream files, `.github/workflows/release-app.yml`, `crates/app/src/services/updater.rs`,
  `ui/src/features/settings/panes/Updates.tsx`, README, `CONTRIBUTING.md`, `docs/user/**`,
  `.github/ISSUE_TEMPLATE/bug_report.yml`, `.github/release-notes-linux.md`, new `docs/plan/09-launch-checklist.md`. The
  packages job in `platform-check.yml` after slice `build` is merged. The website and ROADMAP keep saying "coming".
- `latest.json` gets entries for AppImage, deb and rpm on both architectures, named as the updater looks them up
  (`{os}-{arch}-{bundle}`, then `{os}-{arch}`). Saving happens before an update, as on Windows. A cancelled password prompt
  is not an error screen.
- CI proof in plain containers of Ubuntu 24.04, 26.04 and Fedora: install, `--smoke` under Xvfb, install over it,
  uninstall; projects and settings stay. `desktop-file-validate` and `appstreamcli validate` pass. Sizes: AppImage
  ≤ 100 MB, deb/rpm ≤ 20 MB. Say in the docs what an AppImage needs on Ubuntu (`libfuse2`) and recommend the `.deb` there.

### integrate (wave 3)
Outcome: everything works together. Issue "Acceptance criteria", as far as the finish line reaches.
- Compare every Linux picture with the Mac one, fix differences, measure budgets on CI, project round trip
  Mac ⇄ Linux ⇄ Windows with an empty diff, remove `LATER(issue-9)`, update `CLAUDE.md` and the overview (§3, §5.1).
