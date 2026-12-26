#!/usr/bin/env bash
# Copy the built Linux packages under their release names and check their sizes.
#   scripts/linux/collect-packages.sh <x64|arm64> <out-dir>
set -euo pipefail
cd "$(dirname "$0")/../.."
arch="${1:?usage: collect-packages.sh <x64|arm64> <out-dir>}"
out="${2:?usage: collect-packages.sh <x64|arm64> <out-dir>}"
version="$(python3 -c 'import json; print(json.load(open("crates/app/tauri.conf.json"))["version"])')"
bundles="${CARGO_TARGET_DIR:-target}/release/bundle"
mkdir -p "$out"

too_big=0
collect() {
  local kind="$1" limit_mb="$2" src file bytes
  src="$(find "$bundles" -maxdepth 2 -type f -name "*.$kind" -print -quit)"
  [ -n "$src" ] || { echo "::error::no .$kind in $bundles"; exit 1; }
  file="$out/PaperWriter_${version}_${arch}.$kind"
  install -m 0755 "$src" "$file"
  bytes="$(stat -c%s "$file")"
  echo "$kind $arch: $((bytes / 1024)) KiB (budget $limit_mb MB)" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
  if [ "$bytes" -gt $((limit_mb * 1024 * 1024)) ]; then
    echo "::error::.$kind exceeds $limit_mb MB"
    too_big=1
  fi
}
collect AppImage 100
collect deb 25
collect rpm 25
ls -lh "$out"
exit "$too_big"
