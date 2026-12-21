#!/usr/bin/env bash
# Fetch the prebuilt PDFium dylib (bblanchon/pdfium-binaries, pinned version + sha256)
# into vendor/pdfium/ (gitignored). The app loads it from (in order) $TW_PDFIUM_LIB,
# Contents/Frameworks/libpdfium.dylib (bundle, see tauri.conf.json bundle.macOS.frameworks),
# then vendor/pdfium/lib/libpdfium.dylib (dev builds).
#
#   scripts/fetch-pdfium.sh              # host arch (arm64 or x64)
#   scripts/fetch-pdfium.sh --universal  # arm64 + x64 (release bundles)
#
# The version must match the `pdfium_<n>` feature of `pdfium-render` in crates/pdf/Cargo.toml.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"

VERSION="8125"   # chromium/8125
sha256_of() {
  case "$1" in
    mac-arm64) echo "4939bd935ac83ddc09a3a4f038bc43a19cea1660316a3667f26cb07a070e139d" ;;
    mac-x64) echo "8a5193535b80c7215d8932f6647ae5097465b6dba2811602c21e120c2af112b0" ;;
    mac-univ) echo "0cf06803b9a4acc489fc967a1b05990622ca1cf41fa027ff9cc89eeab9b19279" ;;
  esac
}

case "$(uname -s)" in
  Darwin) ;;
  *) echo "fetch-pdfium: only macOS is supported for now" >&2; exit 1 ;;
esac
if [ "${1:-}" = "--universal" ]; then
  target="mac-univ"
elif [ "$(uname -m)" = "arm64" ]; then
  target="mac-arm64"
else
  target="mac-x64"
fi

dest="$root/vendor/pdfium"
stamp="$dest/.version"
if [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$VERSION-$target" ] && [ -f "$dest/lib/libpdfium.dylib" ]; then
  echo "pdfium $VERSION ($target) already in $dest"
  exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
url="https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$VERSION/pdfium-$target.tgz"
echo "Downloading $url"
curl -fsSL --retry 3 -o "$tmp/pdfium.tgz" "$url"
got="$(shasum -a 256 "$tmp/pdfium.tgz" | cut -d' ' -f1)"
if [ "$got" != "$(sha256_of "$target")" ]; then
  echo "fetch-pdfium: sha256 mismatch for pdfium-$target.tgz: got $got" >&2
  exit 1
fi
mkdir -p "$tmp/x"
tar -xzf "$tmp/pdfium.tgz" -C "$tmp/x"
rm -rf "$dest"
mkdir -p "$dest/lib"
cp "$tmp/x/lib/libpdfium.dylib" "$dest/lib/"
cp "$tmp/x/LICENSE" "$dest/" 2>/dev/null || true
[ -d "$tmp/x/licenses" ] && cp -R "$tmp/x/licenses" "$dest/"
# Loaded from Contents/Frameworks next to the executable's @rpath.
install_name_tool -id "@rpath/libpdfium.dylib" "$dest/lib/libpdfium.dylib"
# Drop local symbols (7.0 → 5.7 MB; overview §9 budget ≤ 6 MB), then re-sign ad hoc.
strip -x "$dest/lib/libpdfium.dylib" 2>/dev/null
codesign --force --sign - "$dest/lib/libpdfium.dylib" 2>/dev/null || true
echo "$VERSION-$target" > "$stamp"
echo "pdfium $VERSION ($target) → $dest/lib/libpdfium.dylib ($(du -h "$dest/lib/libpdfium.dylib" | cut -f1))"
