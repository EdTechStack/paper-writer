#!/usr/bin/env bash
# Collect the Linux bundles built by release-app.yml, rename them for the
# release page and make sure every updater artifact has a signature.
#   scripts/linux/collect-release.sh <x64|arm64> <out-dir>
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
arch="${1:?usage: collect-release.sh <x64|arm64> <out-dir>}"
out="${2:-artifacts}"
version="$(python3 -c 'import json; print(json.load(open("crates/app/tauri.conf.json"))["version"])')"
tauri="ui/node_modules/.bin/tauri"
bundles="${CARGO_TARGET_DIR:-target}/release/bundle"
mkdir -p "$out"

appimage="$(find "$bundles/appimage" -maxdepth 1 -name '*.AppImage' -print -quit)"
deb="$(find "$bundles/deb" -maxdepth 1 -name '*.deb' -print -quit)"
rpm="$(find "$bundles/rpm" -maxdepth 1 -name '*.rpm' -print -quit)"
test -n "$appimage" && test -n "$deb" && test -n "$rpm"

sign() {
  local file="$1"
  if [ ! -f "$file.sig" ]; then
    "$tauri" signer sign --app-version "$version" "$file"
  fi
}

# AppImage: the updater installs the compressed archive; keep the plain file too.
app_updater="$(find "$bundles/appimage" -maxdepth 1 -name '*.AppImage.tar.gz' -print -quit || true)"
updater_name="PaperWriter_${version}_${arch}.AppImage.tar.gz"
if [ -n "$app_updater" ] && [ -f "$app_updater.sig" ]; then
  cp "$app_updater" "$out/$updater_name"
  cp "$app_updater.sig" "$out/$updater_name.sig"
else
  tmp="$(mktemp -d)"
  cp "$appimage" "$tmp/$(basename "$appimage")"
  tar -czf "$tmp/$updater_name" -C "$tmp" "$(basename "$appimage")"
  "$tauri" signer sign --app-version "$version" "$tmp/$updater_name"
  cp "$tmp/$updater_name" "$out/$updater_name"
  cp "$tmp/$updater_name.sig" "$out/$updater_name.sig"
  rm -rf "$tmp"
fi
app_name="PaperWriter_${version}_${arch}.AppImage"
cp "$appimage" "$out/$app_name"
chmod +x "$out/$app_name"

for pair in "deb:$deb" "rpm:$rpm"; do
  kind="${pair%%:*}"
  src="${pair#*:}"
  name="PaperWriter_${version}_${arch}.$kind"
  cp "$src" "$out/$name"
  if [ -f "$src.sig" ]; then
    cp "$src.sig" "$out/$name.sig"
  else
    sign "$out/$name"
  fi
done

bytes=$(stat -c%s "$out/$app_name")
echo "AppImage $arch: $((bytes / 1024)) KiB (budget 100 MB)" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
if [ "$bytes" -gt $((100 * 1024 * 1024)) ]; then echo "::error::AppImage exceeds 100 MB"; exit 1; fi
for kind in deb rpm; do
  file="$out/PaperWriter_${version}_${arch}.$kind"
  bytes=$(stat -c%s "$file")
  echo "$kind $arch: $((bytes / 1024)) KiB (budget 20 MB)" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
  if [ "$bytes" -gt $((20 * 1024 * 1024)) ]; then echo "::error::$kind exceeds 20 MB"; exit 1; fi
done
ls -lh "$out"
