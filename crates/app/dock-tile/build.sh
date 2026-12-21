#!/usr/bin/env bash
# Build the Dock tile plug-in (universal) into target/dock-tile/. Run by the Tauri bundler
# (`beforeBundleCommand`); tauri.conf.json copies it to Contents/PlugIns/.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$here/../../../target/dock-tile/PaperWriterDockTile.docktileplugin/Contents"
rm -rf "$out" && mkdir -p "$out/MacOS"
cp "$here/Info.plist" "$out/Info.plist"
clang -bundle -fobjc-arc -O2 -mmacosx-version-min=14.0 -arch arm64 -arch x86_64 \
  -framework AppKit "$here/DockTile.m" -o "$out/MacOS/PaperWriterDockTile"
# Ad-hoc sign the plug-in before the bundler signs the app: codesign --strict
# rejects an unsigned nested bundle (Issue 7 ad-hoc signing).
codesign --force --sign - "$out/MacOS/PaperWriterDockTile"
codesign --force --sign - "$out/.."
echo "dock tile plug-in → $out/.."
