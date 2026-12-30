# Paper Writer: agent guide

Read `docs/plan/00-overview.md` first, then the issue file you work on. This file is the
short practical companion: how to build, run, verify and where things go.

## Toolchain
- Rust pinned in `rust-toolchain.toml` (run `source ~/.cargo/env` in fresh shells).
- Node + pnpm. UI lives in `ui/` (`pnpm -C ui install`).
- Typst crates: latest stable at implementation time (currently **0.15.1**).

## Everyday commands
| What | Command |
|---|---|
| Run app (demo world) | `scripts/dev.sh --demo` (starts Vite on `$TW_DEV_PORT`, default 1420) |
| Onboarding review | `scripts/dev.sh --demo --fresh --onboarding` |
| Snapshot screens | `scripts/snap.sh 00B 18F 11A` → `.context/screens/issue-1/<code>.png` |
| Regenerate IPC bindings | `cargo bindings` (alias for `cargo run -q -p app --features bindings --bin export-bindings`) (writes `ui/src/ipc/bindings.ts`) |
| Rust checks | `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` |
| UI checks | `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint` |

Parallel worktrees: give each its own port, e.g. `TW_DEV_PORT=1431 scripts/snap.sh 00B`.

## Screenshots / design comparison
- No Screen Recording permission is needed: `--snapshot <png>` renders the real WebKit view to a
  PNG (`crates/app/src/snapshot.rs`). The page is laid out at exactly **1520×930 CSS px** (the
  design's "Window" frame), so the PNG is 1.6× the design size. Native traffic lights are not in
  the PNG (the design draws them; the app uses real ones at the same spot).
- The UI must call `commands.devScreenReady()` once a screen is fully rendered (data loaded,
  `document.fonts.ready`, entrance animations settled). In `--snapshot` mode that triggers capture.
- `--screen <code>` (e.g. `18F`, `11D`) is a deterministic deep link: demo data, time frozen to
  the seed date (`Bootstrap.frozen_now`). Each issue adds deep links for its artboards.
- Compare against Paper: screenshot the artboard's **"Window"** child node (not the artboard,
  which includes the presentation gradient). Pull exact values with `get_jsx`
  (`includeNodeIds: false`) / `get_computed_styles`; never eyeball from screenshots.

- **Check a release, not only Vite**: the release's security rules (CSP) apply only to a UI that is inside the app.
  `pnpm -C ui build && cargo build -p app --features tauri/custom-protocol`, then
  `cargo xtask snap --bundled 03A 05A` (`00S` and `A11Y` are dev-only). A screen whose UI throws an error fails.

## Windows (Issue 8)
- **One codebase, one look**: only the window frame, shortcuts, words and platform services differ. UI asks
  `~/lib/platform` (`isMac`), Rust uses `cfg!`/`#[cfg]`; paths and words live in `tw_core::{paths, words}`.
- **See the Windows look on the Mac**: `VITE_TW_PLATFORM=windows scripts/snap.sh 00B 16C` (Vite keeps the platform it
  was started with: stop it before you change).
- **Check the Windows code on the Mac**: `cargo xwin clippy --workspace --all-targets --target
  x86_64-pc-windows-msvc -- -D warnings`. It needs `vendor/pdfium/lib/pdfium.dll`; `cargo xtask fetch-pdfium --target
  win-x64` replaces the folder, so put the Mac library back beside it.
- **Real Windows**: `.github/workflows/platform-check.yml` runs clippy, tests, smoke and TeX on every pushed branch.
  Words in the last commit message add more: `[screens]`, `[installer]`, `[arm]`; `[skip ci]` = nothing.
- **Strings**: shortcuts come from `~/shell/keyboardMap.ts`, never as glyphs in text; copy that names the computer uses
  the `{ mac, windows, linux }` form in `ui/src/i18n/en`.
- **Frame**: windows are frameless off the Mac. `CaptionButtons.tsx` draws the buttons, `caption.rs` gives the maximize
  button Snap Layouts, `AppMenu.tsx` + `menuModel.ts` mirror `menu.rs` (a test fails when they drift).
- **Files**: names that Windows can't store are refused (`tw_core::names`); projects are LF on every system.

## Linux (Issue 9)
- **Linux box**: `scripts/linux.sh <command>` runs it for this checkout in an Ubuntu 24.04 Docker box (aarch64 on
  the Mac); `scripts/linux.sh --gui <command>` adds Xvfb, openbox and D-Bus. Target, `vendor/`, `components/dist`,
  `ui/node_modules`, `ui/dist` are separate Linux volumes: run `scripts/linux.sh cargo xtask fetch-pdfium` once and
  `scripts/linux.sh pnpm -C ui install --frozen-lockfile`. One Linux build at a time (`TW_LINUX_JOBS=6`). Never
  remove containers, images or volumes you did not start; name your own containers `tw-int-…`. Disk under 45 GB free
  → stop.
- **CI**: `platform-check.yml` runs Linux clippy + tests + smoke on every push to `09/**`; `[screens]` adds the
  Linux pictures (`screens-linux-<arch>`), `[arm]` adds aarch64, `[packages]` builds the AppImage, `.deb` and `.rpm`
  and runs `scripts/linux/test-package.sh` in Ubuntu, Debian and Fedora containers. Packages are built on Ubuntu 22.04
  (`scripts/linux/build-packages.sh`, sizes in `collect-packages.sh`: AppImage ≤ 100 MB, deb/rpm ≤ 25 MB); release
  signatures are made in `release-app.yml` (`Updater signatures`), and `latest.json` has the `linux-<arch>-{appimage,deb,rpm}`
  entries plus `linux-<arch>` for the AppImage.
- **Update proof**: `scripts/linux/build-update-packages.sh` builds throwaway old/new versions with a temp key and
  temp configs (never the real key, repo version unchanged; the proof build skips fat LTO for the 7 GB box);
  `scripts/linux/test-update.sh` serves `latest.json` and checks AppImage (plain `.AppImage`), deb (Ubuntu) and rpm
  (Fedora) in containers: install + restart new, closed prompt (`pkexec` 126: old starts again, nothing changes),
  failed install (`pkexec` 127/dpkg error: writes `<data>/update-failed`, next check offers Download instead of
  installing again) and bad signature. `TW_UPDATER_AUTO_INSTALL=1` (install without a click, once
  per data folder) exists only in these packages: cargo feature `update-proof`, never in a release.
- **System services**: XDG paths live in `tw_core::paths` (data/config/cache/state, env overrides, relative values
  ignored); every child goes through `tw_core::process` (minimal env, own process group, `PR_SET_PDEATHSIG`), and
  `scrub_appimage_env()` removes everything that leads into the AppImage from the app after the webview starts (GTK
  settings schemas and pixbuf loaders are pre-warmed first for the native file dialog; helpers only get the base
  env). Keyring is the Secret
  Service via pure-Rust D-Bus (`crates/github` + `tw_core::keychain::entry`); without a keyring the sign-in is session-only and the
  quiet notice follows board 17B (`ui/src/features/settings/panes/Account.tsx`, `docs/user/linux-keyring.md`).
  Reveal uses `FileManager1.ShowItems` with `xdg-open` fallback; Trash uses the freedesktop trash.
- **Graphics**: `crates/app/src/graphics.rs` picks the WebKitGTK environment before the webview starts (DMA-BUF off,
  then compositing off; never overrides the user's env), stores the safe-graphics setting, and marks a start that
  never painted (`graphics-last-start` in the data folder); `TW_GRAPHICS_ENV` marks the variables the app set so a
  Restart does not take them for the user's. `window.rs` shows every window (main, Preview, Notes, About) after 8 s
  even when no paint arrived; `tune_text_rendering()` picks slight hinting. Settings › General follows board 17C.
- **Frame and look**: Linux windows are frameless, rounded when composited (12 px), square with an inside line
  without a compositor; caption buttons follow `gtk-decoration-layout` (`caption.rs`, `ui/src/shell/CaptionButtons.*`).
  Words and shortcuts use the `linux` variants (`ui/src/i18n/en`, `~/lib/platform.ts`, `~/shell/keyboardMap.ts`).
- **Pictures and round trip**: Linux snapshots are 1520×930 under Xvfb (`screens-linux-<arch>` artifacts; compare with
  the Mac pictures via `sheets.py`); `00S`, `A11Y` and the scrollbar in snapshots are dev-only differences. A project
  with umlauts, spaces and mixed case in file names round-trips Mac ⇄ Linux ⇄ Windows
  (`crates/vcs/tests/round_trip.rs`, `fixtures/roundtrip/{typst,latex}`).
- **Helpers**: `tw_core::{paths,fsutil,process,names,words}`, `ui/src/lib/platform.ts`, `ui/src/ipc/scheme.ts`,
  `scripts/linux/{build-packages,collect-packages,test-package*,build-update-packages,test-update*}.sh`,
  `scripts/linux.sh`, `crates/app/src/{graphics,window,caption,single_instance}.rs`.

## Layout & naming
- Crates live in `crates/<name>`; the package name equals the dir name, except `crates/core`
  whose package is **`tw-core`** (`core` collides with Rust's `core`).
- Tauri host: `crates/app` (lib `app_lib`, bin `paper-writer`, bin `export-bindings`).
  - Commands: `crates/app/src/commands/<domain>.rs`, `#[tauri::command] #[specta::specta] async fn domain_verb(...) -> AppResult<T>`.
    Register every command **and** event in `specta_builder()` in `crates/app/src/lib.rs`, then regenerate bindings.
  - Events: `crates/app/src/events.rs` (`domain://what`).
  - Domain logic belongs in the domain crates; `commands/*` stay thin.
- IPC types: derive `specta::Type`. `u64` is exported as `number` (bigint cast enabled).
  Avoid JS reserved words (`private`, `default`, …) as command argument names.
- UI: `ui/src/{ipc,design,components,shell,features,lib}`; alias `~/` = `ui/src/`.
  - `~/ipc/client`: `call()` → `Result<T>`, `unwrap()` throws `IpcError`. Never hand-write IPC types.
  - `~/ipc/mock`: `mockCommands({ snake_case_cmd: (args) => … })` for vitest.
  - Tokens only (`var(--c-…)`) in CSS; CSS Modules per component (`Foo.module.css`).
  - Motion only through `~/design/motion` (springs from overview §8).
- Later-issue work: `// LATER(issue-N): …`. No other TODOs.

## UI plumbing (how a feature plugs into the shell)
- **Route view**: `registerView("home" | "templates" | "onboarding" | "reader" | "project:<view>", Component)` (`~/shell/router`); component gets `{ route }`. Use `lazy()` for heavy views. Navigate with `router.navigate(route)`, `back()`, `forward()`, `reset(route)`.
- **Toolbar**: `useToolbar(() => ({ title, subtitle, trailing, actions, layout }))` inside the view (`~/shell/toolbarStore`). Back/Forward appear in the shell toolbar only while the sidebar is collapsed.
  - **Columns** (`layout: { side?, gutter? }`) mirror a body of flexible list + fixed right pane: `trailing` ends at the list edge, `actions` at the pane's right edge (`gutter` inset, default 20). `side` = the right pane's width (Library inspector `340`, Citations studio `360`; omit while it is hidden). The actions column never shrinks below its content.
  - `ToolbarGroup` (`items: { id, icon, label, shortcut?, on }`) is the icon-only toggle group (no text); on = white segment + filled glyph.
  - `FilterSortButton` (`sections` with `value`/`onChange`, first = Show) + `filterSortSubtitle(...)` build the filter & sort button/menu and its subtitle.
- **Sheets**: `<Sheet open onClose onConfirm width label>`; for deep-linkable sheets use `registerOverlay("id", C)` (`~/shell/overlays`).
- **Slots**: `palette.register(C)` (⌘K), `settings.register(C)` (10A panel), `switcher.register(C)` (00E popover); open with `palette.open()`, `settings.open("account")`, `switcher.open()`.
- **Popover/Menu/Select**: `<Popover anchor placement material>`, `<MenuPopover items onSelect filterable>`, `<Select variant="popup"|"inline">`.
- **Toast**: `toast.show({ title, meta, tone, actions, timestamp, duration })`.
- **Actions**: `registerAction(id, fn)` (ids match `crates/app/src/menu.rs`); keyboard + native menu both call `dispatch(id)`.
- **Buttons**: `<Button variant="create" label="Add Paper ⌘N" icon={<Create />} />` is the 30 px blue "+" circle; `<IconButton variant="control" on={…} label icon>` is the 30 px filter/Select circle (`small` = 28). One 30 px shape for primary/secondary.
- **Bottom bars**: import `~/components/BottomBar.module.css` and compose `bottom.bar` + `bottom.line` (`+ bottom.center`) so every floating pill is 36 px on the same 12 px line.
- **Deep links**: `registerScreen("18F", { route, setup })`; data-loading components call `useScreenReady(() => loaded())`; `devScreenReady()` fires once fonts, gates and animations settle.
- **Data**: `bootstrap()`, `now()` (frozen in `--screen`), `projects` store + `refetchProjects()` (auto on `projects://changed`), `optimistic(apply, run, onError)` (`~/lib/optimistic`), `setProjectNav({ counts, collections, outline })`.
- **New Project** is a route with seven steps (`~/features/projects/newProject`): open it only via `openNewProject(prefill?)`
  (`~/features/projects/newProjectRequest`). Answers live in its `store.ts`, rules in `model.ts`, the page on the right comes
  from `new_project_preview` (template and fonts: `PreviewPane` with `source`). The ready-made documents
  (`templates/*/previews`) and 18H's page are generated: `TW_WRITE_PREVIEWS=1 cargo test -p app --lib write_ready_made_documents -- --ignored`
  (the university logo must stay the placeholder); template facts come from the template's manifest, never from a table in the UI.
- **Citation styles**: the one table is `crates/core/src/citation.rs`; the picker is `~/features/citations/styles`, its pages are
  generated by `crates/xtask/src/citation_examples.rs` (never edit them by hand).
- Components: `~/components`; icons: `~/design/icons` (+ `iconByName`); brand mark: `appIconSrc()` (`~/features/settings/appIcon`, the chosen `/brand/app-icon-<id>.svg`; regenerate with `cargo xtask icons`).
