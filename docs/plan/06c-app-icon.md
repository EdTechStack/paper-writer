# Issue 6c: App icon (`@_`) with a picker

> Read `00-overview.md` first. Requires Issue 6b merged; lands before Issue 7. Added 2026-12-09.
> This is the icon redesign that Issue 7 §1 left open (`LATER(icon-redesign)`). The owner calls the designs
> finished. Design: Paper file "Thesis App", page **"Icon"**:
> https://app.paper.design/file/01M6KMWEXRH83MJCS6E719RBDK/PaE/a2NR6
> Small issue: one lead agent, no worker fan-out needed.

## Goal (plain words)
- The app ships the new `@_` icon everywhere: Finder, Dock, Launchpad, Spotlight, ⌘-Tab, the DMG, and the app's
  own marks (onboarding 11A–11F, the LaTeX alert, the About window from Issue 7).
- **Automatic (default):** **App Icon White** when macOS is in Light Mode, **App Icon Dark** in Dark Mode. It
  switches as soon as the system appearance changes, with no relaunch.
- In **Settings › General › Appearance** the user can choose a fixed icon instead: White, Dark, Ink,
  Hyperlink, Graphite or Vellum. The choice applies at once, stays after a relaunch, and also shows in the Dock
  while the app is closed (if the app is kept in the Dock).

## Owner decisions
Decided (2026-12-09):
- D1 Six artworks, as drawn on the "Icon" page: **White**, **Dark**, **Ink** (was Blue), **Hyperlink** (was
  Blue 2), **Graphite** (was Gray), **Vellum** (was Translucent; renamed by the owner's request 2026-12-09). The
  older "Icon Ideas" and "@_ Light (editable)" artboards are history; don't use them.
- D2 The default is **Automatic** (White in Light Mode, Dark in Dark Mode). Any other choice overrides it.
- D3 Every artwork gets the macOS 26 **glass rim** (Paper layer "Rim": dark 1 px edge + bright highlight top-left
  and bottom-right; a softer variant on White). Approved 2026-12-09 together with the picker board (page "Fixes",
  "10A Settings — General · App icon (6c)"). The `.icon` document has no rim: macOS 26 draws its own.

Confirmed at gate 1 (2026-12-09, all as recommended):
| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| R1 | Where a chosen icon (not Automatic) shows | **The Dock (running and closed), ⌘-Tab and the app's own marks.** Finder, Launchpad and Spotlight keep Automatic. | macOS only lets an app change its *bundle* icon by writing an `Icon\r` file into the `.app`. That breaks the ad-hoc code signature (Gatekeeper then refuses the app). It also needs write access to `/Applications`, and every auto-update (Issue 7) would undo it. This is the same limit every Mac app with alternate icons has. |
| R2 | "Translucent" (now Vellum) | **Ship the sand tile exactly as drawn**, as a fixed artwork. | It is not the same as macOS 26's system "Clear" icon style. That style still works with Automatic, because the system builds it from the icon's layers (§2). |
| R3 | macOS 14/15 (no system dark icons) | **Automatic = White in Finder.** While the app runs, the Dock icon still follows the appearance. | Dark and tinted app icons only exist from macOS 26 on. |
| R4 | Picker look | **One row of 7 tiles (40 px tile in a 52 px slot)** under the Appearance rows in 10A General: "Automatic" (a tile split down the middle, White/Dark) followed by the six artworks. Each tile has a caption, and the selected tile gets the blue selection ring. It is designed in Paper first (task 0). | Same pattern as macOS 26 System Settings › Appearance › "Icon & widget style". |

## Artwork (exact values from Paper; never eyeball them)
All six artworks share one layout on the macOS 1024 grid. Tile 824×824 at (100,100), radius 185. `@` in **Inter
Regular** 313.3 px, line-height 379.1, at (236.2,169.5). Cursor 130×26 at (561.5,508.5), radius 3. Tile shadows
(all six): `inset 0 3px 2px #FFFFFFB3`, `inset 0 -3px 2px #0000001F`, `0 10px 22px #00000047`. Gradients are
vertical (180°) and interpolated in oklab.

| Artwork | Tile gradient | `@` + cursor fill | Edge |
|---|---|---|---|
| White | `#FFFFFF → #EBEBEB` | `#4D4D4D → #000000` | 1 px `#DDDDDD` stroke on `@` and outline on cursor |
| Dark | `#2E2E32 → #161616` | `#FFFFFF → p3(0.782)` | none |
| Ink | `#2F68E7 → #2050BB` | `#FFFFFF → p3(0.782)` | none |
| Hyperlink | `#009CFF → #007BFF` | `#FFFFFF → p3(0.782)` | none |
| Graphite | `#A0A0A3 → #7F7F84` | `#FFFFFF → p3(0.782)` | none |
| Vellum | `#B4AC9B → #DFDCCF` | `#FFFFFF → p3(0.900)` | 1 px `#FFFFFF` stroke/outline |

The cursor gradient starts far above its box (e.g. `-969.95%`), so on screen it is almost a solid end colour.
Re-read it with `get_jsx`/`get_computed_styles` at build time anyway; Paper wins over this table.

## Tasks

### 0. Paper (before any UI code)
- [x] Design the "App icon" row in a copy of **10A General** on page "Fixes" (R4), with the selected state and
      Automatic selected. Show the owner, wait for approval. The icon artworks themselves are final and unchanged.

### 1. Artwork sources (one command, every format)
- [x] One hand-made source, `crates/app/icons/src/glyph.svg` (the `@` **outlined** from Inter 4.001 Regular,
      opsz 32, plus the cursor). Colours, shadows and rims live in `crates/xtask/src/icons.rs` (`ARTWORKS`), copied
      from the JSX; the oklab gradients are approximated with 9 sRGB stops. Ids: `white`, `dark`, `ink`,
      `hyperlink`, `graphite`, `vellum`.
- [x] `cargo xtask icons` (Rust, `resvg`) replaces `scripts/make-icons.sh` (delete it). It writes:
  - `icons/icon.icns` + bundle PNGs from **White** (the fallback for macOS 14/15 and for tools that read `.icns`);
  - `icons/AppIcon.icon`, an Icon Composer document (`icon.json` + layer SVGs). It has a background layer (the tile
    gradient) and one foreground group (`@` + cursor) with **Liquid Glass effects off** so it looks flat as in
    Paper, plus a **Dark** appearance taken from the Dark artwork. macOS 26 builds Clear and Tinted from these
    layers;
  - `icons/variants/<id>.png` at 512 px (for the Dock at runtime) and `ui/public/brand/app-icon-<id>.svg`
    (the app's own marks).
  This is the command Issue 7 §1 asks for; Issues 8/9 add `.ico`/Linux PNGs to it.
- [x] Update `crates/app/icons/src/README.md` (what each file is, how to regenerate it).

### 2. Bundle: Automatic in Finder/Dock/Launchpad
- [x] Compile `AppIcon.icon` into `Assets.car` with `actool` (Xcode 26+; present locally). Set `CFBundleIconName =
      AppIcon` in the bundle's Info.plist next to `CFBundleIconFile` (`.icns` fallback). First check whether
      the Tauri bundler in use (`@tauri-apps/cli` 2.12.x) already supports `.icon` files. **It does** (listed in
      `bundle.icon`; it runs `actool` and sets `CFBundleIconName`); with Xcode < 26 it skips `Assets.car` with a
      warning, so CI never breaks.
- [x] Copy `icons/variants/*.png` into `Contents/Resources/AppIcons/` (Tauri `bundle.resources`).
- [ ] Verify on macOS 26: with System Settings › Appearance › Light/Dark and the icon styles Default/Dark/Clear/
      Tinted, Finder and Dock show White/Dark/the system styles. Take a screenshot of each.

### 3. Choice, storage, runtime switching
- [x] `tw-core` settings: `GeneralSettings.app_icon: AppIcon` (`automatic` default, `white`, `dark`, `ink`,
      `hyperlink`, `graphite`, `vellum`; old files and unknown values load as `automatic`; `specta::Type`).
      It is changed through the existing general settings update command (no new command unless that command
      can't express it), then regenerate the bindings.
- [x] `crates/app/src/app_icon.rs` (macOS, `objc2-app-kit`; other platforms no-op with `LATER(issue-8)` /
      `LATER(issue-9)`), applied at startup and on every change:
  - **fixed choice** → `NSApp.setApplicationIconImage(<variant png>)` (Dock while running and ⌘-Tab);
  - **automatic** → set White/Dark ourselves and update it on `AppleInterfaceThemeChangedNotification` (the
    app's windows are forced Light, so not `effectiveAppearance`). Owner test 2026-12-09: leaving it to the system
    (`nil` + `Assets.car`) does **not** follow Dark Mode, because macOS 26+ picks the Dark icon from the *icon
    style* (Appearance › Icon style), not from Dark Mode. Finder/Launchpad still follow the icon style (R1);
  - mirror the choice into the app's user defaults (`io.github.edtechstack.paperwriter`, key `AppIcon`) and post the
    distributed notification `io.github.edtechstack.paperwriter.AppIconChanged` (needed by §4).
- [x] No new event: the UI owns the settings document, so its marks update from the store.

### 4. Dock tile while the app is closed
- [x] A tiny `NSDockTilePlugIn` bundle (`paper-writerDockTile.docktileplugin`, Objective-C, built by `clang`
      in the build script, placed in `Contents/PlugIns/`, Info.plist key `NSDockTilePlugIn`). It reads `AppIcon`
      from the app's defaults and draws the variant PNG from `Resources/AppIcons/`; `automatic` (or no value yet)
      draws White/Dark by Dark Mode. It listens for `…AppIconChanged` and `AppleInterfaceThemeChangedNotification`. It is signed with the bundle (`codesign --deep -s -`).
- [ ] Verify: keep the app in the Dock, choose Ink, quit, and the Dock still shows Ink. Then choose Automatic,
      quit, and the Dock follows Light/Dark.

### 5. UI
- [x] The picker row in `ui/src/features/settings/panes/General.tsx` (Appearance section), built to the approved
      Paper row. Keywords "icon dock app logo". The tiles are a radio group: arrow keys move between tiles, and
      VoiceOver reads each name.
      The change is applied with `optimistic(...)`. If saving fails, it rolls back and shows the inline error, the
      same as the other rows.
- [x] One `appIconSrc()` helper (`~/features/settings/appIcon.ts`, next to the store it reads). It returns `/brand/app-icon-<id>.svg` for the chosen
      icon; **Automatic → White**, because the app UI is light-only. `AppMark`, the LaTeX alert in
      `CompilerSection`, and later the About window use it instead of the hard-coded `/brand/app-icon.svg`
      (remove that file once nothing uses it, and update the test in `LatexForm.test.tsx`).
- [x] Deep link `10A-general` shows the row. Snapshot it with `scripts/snap.sh 10A-general` and compare it with the
      Paper row.

### 6. Docs
- [x] `07-release-open-source.md`: remove `LATER(icon-redesign)` from the allowed markers (§1 already points
      here).
- [x] `00-overview.md`: settings section (`app_icon`). The issue table and screen map already list 6c.

## Verification
- `cargo xtask icons` is reproducible: running it twice gives no git diff. Each `variants/<id>.png` is
  compared with a Paper `get_screenshot` of its artboard (scale 1, ΔE < 2 away from anti-aliased edges).
  Side-by-side PNGs go in `.context/screens/issue-6c/`.
- Built `.app` (`tauri build --bundles app`): `assetutil --info Contents/Resources/Assets.car` lists AppIcon
  with a Dark appearance; `codesign --verify --deep --strict` passes; the plugin is in `Contents/PlugIns/`.
- Manual matrix on macOS 26 (screenshots in `.context/screens/issue-6c/`): Light × Automatic, Dark × Automatic,
  each fixed choice running, Ink after quitting (Dock), Clear and Tinted system styles × Automatic.
- Unit tests: the settings default and an old `settings.toml` without the field load as `automatic`;
  `appIconSrc()` mapping; picker selection/rollback (vitest with `mockCommands`).
- Standard Rust + UI checks from `CLAUDE.md` pass.

## Acceptance criteria
- [ ] Fresh install, Light Mode: White everywhere. Switching the system to Dark Mode turns the Dock and ⌘-Tab
      icon Dark at once (Finder follows the system icon style).
- [ ] Choosing White/Dark/Ink/Hyperlink/Graphite/Vellum changes the Dock and ⌘-Tab icon at once, survives a
      relaunch, and stays in the Dock after quitting. Choosing Automatic restores the system behaviour.
- [x] The onboarding mark and the LaTeX alert show the chosen icon.
- [x] The app stays validly signed (`codesign --verify --deep --strict`); nothing is written into the `.app` at
      runtime.
- [x] `scripts/make-icons.sh` and the old Liquid Glass `icon-1024.svg` are gone; no `LATER(icon-redesign)` is left.

## Non-goals
Changing the Finder/Launchpad icon for a fixed choice (R1). New artworks or edits to the six designs. Windows
and Linux icon switching (Issues 8/9; they get the same `app_icon` setting and apply it to the window/taskbar icon).

## Status (2026-12-09, lead)
Built and checked: `cargo xtask icons` (reproducible, 20 files identical across runs); variants vs Paper
screenshots mean ΔE 0.4–1.3 (body ≤ 0.6; the 4 px rim on the blue tiles ≈ 4 from blur/JPEG);
`tauri build --bundles app` → `Assets.car` with Aqua/DarkAqua/Tintable stacks, both gradients and both glyph
layers, `CFBundleIconName`, `NSDockTilePlugIn`, `PlugIns/paper-writerDockTile.docktileplugin`,
`Resources/AppIcons/*.png`; `codesign --force --deep -s -` then `--verify --deep --strict` passes; the release app in
an isolated demo world applies `app_icon = "ink"` at startup and mirrors `AppIcon = ink` into its defaults.
Snapshots: `.context/screens/issue-6c/` (10A-general, 11A, compare-<id>).
Owner's eye check still open (agents can't capture the Dock): Light/Dark × Automatic in Finder + Dock, each fixed
choice in the Dock and ⌘-Tab, Ink after quitting (Dock tile plug-in), Clear/Tinted system styles.
