#!/usr/bin/env bash
# Build the throwaway "old" and "new" Linux packages for the update proof
# (scripts/linux/test-update.sh). Run on Linux (the scripts/linux.sh box or a CI
# runner), never with the release key: a fresh temporary key pair signs "new".
#
#   scripts/linux/build-update-packages.sh <out-dir>
#
# The version in the repo does not change: temporary Tauri config files (in a
# temp folder) hold the public key and the package versions. The throwaway proof
# uses plain package versions (0.9.0 -> 0.9.1) so RPM needs no prerelease split;
# the old binary still reports the repo Cargo version (0.9.0-rc.5), which the
# updater compares with 0.9.1. The new build temporarily sets the app crate
# version to 0.9.1 and restores Cargo.toml/Cargo.lock on exit.
set -euo pipefail
# Throwaway proof build: skip fat LTO so the 7 GB Linux box can link it.
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-off}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-16}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
out="${1:-.context/update-packages}"
mkdir -p "$out/old" "$out/new"
out="$(cd "$out" && pwd)"

tauri="ui/node_modules/.bin/tauri"
bundle_cfg="crates/app/tauri.linux.package.conf.json"
target_dir="${CARGO_TARGET_DIR:-target}"
host="$(uname -m)"
case "$host" in
  x86_64) pkg_arch=x64 ;;
  aarch64|arm64) pkg_arch=arm64 ;;
  *) echo "unsupported host architecture: $host" >&2; exit 1 ;;
esac

repo_version="$(python3 -c 'import json; print(json.load(open("crates/app/tauri.conf.json"))["version"])')"
# Plain package versions: old = base of the repo version (same if already plain),
# new = next patch. The app binary of the old build stays the repo Cargo version.
read -r old_bundle_version new_version < <(python3 - "$repo_version" <<'PY'
import re, sys
v = sys.argv[1]
base = v.split("-", 1)[0]
parts = base.split(".")
parts[-1] = str(int(parts[-1]) + 1)
print(base, ".".join(parts))
PY
)
old_version="$repo_version"
echo "update proof: old $old_version (package $old_bundle_version) -> new $new_version ($pkg_arch)"

tmp="$(mktemp -d)"
backup="$tmp/repo-backup"
mkdir -p "$backup"
cp crates/app/Cargo.toml Cargo.lock "$backup/"
restore() {
  cp "$backup/Cargo.toml" crates/app/Cargo.toml
  cp "$backup/Cargo.lock" Cargo.lock
  rm -rf "$tmp"
}
trap restore EXIT

# A retry can reuse the throwaway key if the previous run failed after the build;
# on success it is removed again.
key="$out/.key/throwaway.key"
if [ "${TW_UPDATE_REUSE_KEY:-0}" = "1" ] && [ -f "$key" ]; then
  mkdir -p "$out/.key"
else
  rm -rf "$out/.key"
  mkdir -p "$out/.key"
  "$tauri" signer generate -w "$key" --ci --password '' >/dev/null
fi
pubkey="$(tr -d '\n' < "$key.pub")"

pack_current_bundles() {
  local ver="$1" dest="$2"
  rm -rf "$target_dir/release/bundle/appimage" "$target_dir/release/bundle/deb" "$target_dir/release/bundle/rpm"
  local cfg="$tmp/cfg-$ver.json"
  python3 - "$cfg" "$ver" "$pubkey" <<'PY'
import json, sys
cfg, ver, pubkey = sys.argv[1:4]
json.dump({
    "version": ver,
    "plugins": {"updater": {"pubkey": pubkey, "dangerousInsecureTransportProtocol": True}},
}, open(cfg, "w"))
PY
  bash scripts/tauri-build.sh --features update-proof --bundles appimage,deb,rpm --config "$bundle_cfg" --config "$cfg"

  # Same repack as scripts/linux/build-packages.sh: xz .deb with `~` for a
  # prerelease version (dpkg reads `0.9.0-rc.5` as newer than `0.9.0`).
  local deb
  while IFS= read -r deb; do
    local dtmp
    dtmp="$(mktemp -d)"
    dpkg-deb -R "$deb" "$dtmp/root"
    sed -i -E '/^Version:/s/-/~/' "$dtmp/root/DEBIAN/control"
    dpkg-deb --root-owner-group -Zxz -z9 -b "$dtmp/root" "$deb.xz"
    mv "$deb.xz" "$deb"
    rm -rf "$dtmp"
  done < <(find "$target_dir/release/bundle/deb" -maxdepth 1 -name '*.deb' 2>/dev/null)

  # Same 1 MB-block zstd repack of the AppImage as build-packages.sh.
  local app
  while IFS= read -r app; do
    local atmp offset
    atmp="$(mktemp -d)"
    offset="$("$app" --appimage-offset)"
    (cd "$atmp" && "$app" --appimage-extract >/dev/null)
    mksquashfs "$atmp/squashfs-root" "$atmp/image" -comp zstd -Xcompression-level 19 -b 1M \
      -root-owned -noappend -quiet -no-progress
    { head -c "$offset" "$app"; cat "$atmp/image"; } >"$atmp/new"
    install -m 0755 "$atmp/new" "$app"
    rm -rf "$atmp"
  done < <(find "$target_dir/release/bundle/appimage" -maxdepth 1 -name '*.AppImage' 2>/dev/null)

  local src
  src="$(find "$target_dir/release/bundle/appimage" -maxdepth 1 -name '*.AppImage' -print -quit)"
  install -m 0755 "$src" "$dest/PaperWriter_${ver}_${pkg_arch}.AppImage"
  src="$(find "$target_dir/release/bundle/deb" -maxdepth 1 -name '*.deb' -print -quit)"
  install -m 0644 "$src" "$dest/PaperWriter_${ver}_${pkg_arch}.deb"
  src="$(find "$target_dir/release/bundle/rpm" -maxdepth 1 -name '*.rpm' -print -quit)"
  install -m 0644 "$src" "$dest/PaperWriter_${ver}_${pkg_arch}.rpm"
}

build_old() {
  echo "== build old $old_version (package $old_bundle_version) =="
  cp "$backup/Cargo.toml" crates/app/Cargo.toml
  cp "$backup/Cargo.lock" Cargo.lock
  pack_current_bundles "$old_bundle_version" "$out/old"
}

build_new() {
  echo "== build new $new_version (package $new_version) =="
  cp "$backup/Cargo.toml" crates/app/Cargo.toml
  cp "$backup/Cargo.lock" Cargo.lock
  python3 - "$new_version" <<'PY'
import pathlib, re, sys
p = pathlib.Path("crates/app/Cargo.toml")
text = p.read_text()
text2, n = re.subn(r'(?m)^version(?:\.workspace = true| = "[^"]*")$', f'version = "{sys.argv[1]}"', text, count=1)
if n != 1:
    sys.exit("crates/app/Cargo.toml: version line not found")
p.write_text(text2)
PY
  pack_current_bundles "$new_version" "$out/new"
}

if [ "${TW_UPDATE_SKIP_OLD:-0}" = "1" ] && ls "$out/old"/PaperWriter_* >/dev/null 2>&1; then
  echo "== old packages already built in $out/old =="
else
  build_old
fi
build_new

# Sign the finished "new" files, exactly like the "Updater signatures" release step.
private_key="$(cat "$key")"
shopt -s nullglob
for file in "$out/new"/PaperWriter_*_"$pkg_arch".*; do
  case "$file" in *.sig) continue ;; esac
  TAURI_SIGNING_PRIVATE_KEY="$private_key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD='' \
    "$tauri" signer sign --app-version "$new_version" "$file" >/dev/null
done

python3 - "$out/info.json" "$old_version" "$new_version" "$pkg_arch" <<'PY'
import json, sys
path, old, new, arch = sys.argv[1:5]
json.dump({"old_version": old, "new_version": new, "pkg_arch": arch}, open(path, "w"), indent=2)
PY
rm -rf "$out/.key"
echo "update proof packages in $out"
ls -lh "$out/old" "$out/new"
