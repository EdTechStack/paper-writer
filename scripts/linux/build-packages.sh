#!/usr/bin/env bash
# Build the Linux packages (AppImage, .deb, .rpm) for this checkout.
# Used by platform-check.yml and release-app.yml. No updater signatures here: the .deb is
# packed again below, so release-app.yml signs the finished files.
#
# RPM forbids `-` in Version, so prerelease versions (0.9.0-rc.5) are built as
# Version 0.9.0 with Release 0.rc.5; the app still compares updates against its
# Cargo version (services/updater.rs).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
bundles="${1:-appimage,deb,rpm}"
version="$(python3 -c 'import json; print(json.load(open("crates/app/tauri.conf.json"))["version"])')"
common=(--ci --config crates/app/tauri.linux.package.conf.json)
build=(bash scripts/tauri-build.sh)

if [[ "$version" == *-* ]] && [[ ",$bundles," == *",rpm,"* ]]; then
  base="${version%%-*}"
  pre="${version#*-}"
  other="$(printf '%s' "$bundles" | tr ',' '\n' | grep -vx rpm | paste -sd, - || true)"
  if [ -n "$other" ]; then
    "${build[@]}" --bundles "$other" "${common[@]}"
  fi
  rpm_cfg="$(python3 - "$base" "$pre" <<'PY'
import json, sys
base, pre = sys.argv[1], sys.argv[2]
print(json.dumps({"version": base, "bundle": {"linux": {"rpm": {"release": "0." + pre}}}}))
PY
)"
  "${build[@]}" --bundles rpm "${common[@]}" --config "$rpm_cfg"
else
  "${build[@]}" --bundles "$bundles" "${common[@]}"
fi

# Pack again. The .deb: xz instead of gzip, and `0.9.0~rc.5` as its version, because dpkg
# reads `0.9.0-rc.5` as newer than `0.9.0`.
shopt -s nullglob
for deb in "${CARGO_TARGET_DIR:-target}"/release/bundle/deb/*.deb; do
  tmp="$(mktemp -d)"
  dpkg-deb -R "$deb" "$tmp/root"
  sed -i -E '/^Version:/s/-/~/' "$tmp/root/DEBIAN/control"
  dpkg-deb --root-owner-group -Zxz -z9 -b "$tmp/root" "$deb.xz"
  mv "$deb.xz" "$deb"
  rm -rf "$tmp"
done

# The AppImage: 1 MB blocks compress about 6 % better than the 128 KB default; level 22 is the
# smallest zstd makes, and starts just as fast.
for app in "$(realpath "${CARGO_TARGET_DIR:-target}")"/release/bundle/appimage/*.AppImage; do
  tmp="$(mktemp -d)"
  offset="$("$app" --appimage-offset)"
  (cd "$tmp" && "$app" --appimage-extract >/dev/null)
  mksquashfs "$tmp/squashfs-root" "$tmp/image" -comp zstd -Xcompression-level 22 -b 1M \
    -root-owned -noappend -quiet -no-progress
  { head -c "$offset" "$app"; cat "$tmp/image"; } >"$tmp/new"
  install -m 0755 "$tmp/new" "$app"
  rm -rf "$tmp"
done
