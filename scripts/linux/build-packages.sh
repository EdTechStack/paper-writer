#!/usr/bin/env bash
# Build the Linux packages (AppImage, .deb, .rpm) for this checkout.
# Used by platform-check.yml (TW_PACKAGE_NO_SIGN=1) and release-app.yml.
#
# RPM forbids `-` in Version, so prerelease versions (0.9.0-rc.5) are built as
# Version 0.9.0 with Release 0.rc.5; the app still compares updates against its
# Cargo version (services/updater.rs).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
bundles="${1:-appimage,deb,rpm}"
tauri="ui/node_modules/.bin/tauri"
version="$(python3 -c 'import json; print(json.load(open("crates/app/tauri.conf.json"))["version"])')"
common=(--ci --config crates/app/tauri.linux.package.conf.json)
if [ "${TW_PACKAGE_NO_SIGN:-0}" = "1" ]; then
  common+=(--config '{"bundle":{"createUpdaterArtifacts":false}}')
fi

if [[ "$version" == *-* ]] && [[ ",$bundles," == *",rpm,"* ]]; then
  base="${version%%-*}"
  pre="${version#*-}"
  other="$(printf '%s' "$bundles" | tr ',' '\n' | grep -vx rpm | paste -sd, - || true)"
  if [ -n "$other" ]; then
    "$tauri" build --bundles "$other" "${common[@]}"
  fi
  rpm_cfg="$(python3 - "$base" "$pre" <<'PY'
import json, sys
base, pre = sys.argv[1], sys.argv[2]
print(json.dumps({"version": base, "bundle": {"linux": {"rpm": {"release": "0." + pre}}}}))
PY
)"
  "$tauri" build --bundles rpm "${common[@]}" --config "$rpm_cfg"
else
  "$tauri" build --bundles "$bundles" "${common[@]}"
fi

# Tauri packs .deb with gzip; xz keeps the package inside the 20 MB budget.
shopt -s nullglob
for deb in "${CARGO_TARGET_DIR:-target}"/release/bundle/deb/*.deb; do
  tmp="$(mktemp -d)"
  dpkg-deb -R "$deb" "$tmp/root"
  dpkg-deb --root-owner-group -Zxz -z9 -b "$tmp/root" "$deb.xz"
  mv "$deb.xz" "$deb"
  rm -rf "$tmp"
done
