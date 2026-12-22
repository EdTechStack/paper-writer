# App icon sources (Issue 6c)

The design is the Paper page **"Icon"**: six `@_` artworks (White, Dark, Ink, Hyperlink, Graphite, Vellum),
each with a "Rim" layer (the macOS 26 glass edge).

- `glyph.svg` is the only hand-made source: the `@` (Inter 4.001 Regular, opsz 32, 313.3 px, outlined, so
  no font is needed) and the cursor, on the macOS 1024 grid (824 px tile at 100,100).
- Colours, shadows and rims are in `crates/xtask/src/icons.rs` (`ARTWORKS`), copied from Paper's JSX.

Regenerate everything with **`cargo xtask icons`** (running it twice gives no diff):

| Output | Used for |
|---|---|
| `../icon.icns`, `../icon.png`, `../32x32.png`, `../128x128*.png` | bundle icon (White): macOS 14/15, DMG, tools that read PNG/`.icns` |
| `../AppIcon.icon/` | Icon Composer document (White + Dark appearance, glyph without glass). The Tauri CLI compiles it with `actool` (Xcode 27+; Xcode 26's `actool` crashes on this document) into `Assets.car` and sets `CFBundleIconName`; Finder/Launchpad show White or Dark by the system *icon style* (not Dark Mode) and build Clear/Tinted |
| `../variants/<id>.png` (512 px) | Dock/⌘-Tab image (`src/app_icon.rs`; Automatic = White/Dark by Dark Mode) and the Dock tile plug-in (`dock-tile/`, bundled as `Resources/AppIcons/`) |
| `ui/public/brand/app-icon-<id>.svg` | the app's own marks (`appIconSrc()`), the Settings picker |
| `../dmg-background.png`, `../dmg-background@2x.png` | the DMG window background (Paper 14A, 600×400). `src/dmg-background.svg` is the source; its one line of text is outlined from `src/DMSans-Regular.ttf` (OFL), kept for re-deriving the paths |

Check a compiled `.icon`: `xcrun actool AppIcon.icon --compile out --platform macosx --minimum-deployment-target 14.0
--app-icon AppIcon --output-partial-info-plist out/p.plist`, then `xcrun assetutil --info out/Assets.car` must list
two gradients and the vectors `at-cursor` and `at-cursor-dark`. A fresh Xcode needs `sudo xcodebuild -runFirstLaunch`
once before `actool` works.

If `actool` (or `tauri build`) fails with **"Bad file descriptor"**, it was started without a normal stdin (seen in
agent shells and on the `xcode-27` CI runner; the workflows run `tauri build </dev/null`). Run the build from Terminal, or put a wrapper named `actool` first on `PATH`
that execs Xcode's `actool "$@" </dev/null`; a stuck `ibtoold` from such a run is cleared with `pkill -x ibtoold`.
