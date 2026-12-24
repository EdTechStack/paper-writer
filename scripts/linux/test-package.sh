#!/usr/bin/env bash
# Install/start/reinstall/uninstall proof for the Linux packages in plain
# containers (Ubuntu 24.04, Ubuntu 26.04, Debian 12, Fedora).
#   scripts/linux/test-package.sh <dir-with-packages>
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
pkgs="${1:?usage: test-package.sh <dir-with-packages>}"
pkgs="$(cd "$pkgs" && pwd)"
script="$root/scripts/linux/test-package-container.sh"
deb="$(find "$pkgs" -maxdepth 1 -name '*.deb' -print -quit)"
rpm="$(find "$pkgs" -maxdepth 1 -name '*.rpm' -print -quit)"
appimage="$(find "$pkgs" -maxdepth 1 -name '*.AppImage' -print -quit)"
test -n "$deb" && test -n "$rpm" && test -n "$appimage"

run_case() {
  local image="$1" format="$2" file="$3" name
  name="tw-pkg-$(printf '%s-%s' "$image" "$format" | tr -c 'a-zA-Z0-9-' '-')"
  echo "== $image ($format) =="
  docker run --rm --name "$name" \
    -v "$pkgs:/pkgs:ro" -v "$script:/test.sh:ro" \
    -e PKG_FORMAT="$format" -e PKG_FILE="/pkgs/$file" \
    "$image" bash /test.sh
}

for image in ubuntu:24.04 ubuntu:26.04 debian:12; do
  run_case "$image" deb "$(basename "$deb")"
done
for image in ubuntu:24.04 ubuntu:26.04; do
  run_case "$image" appimage "$(basename "$appimage")"
done
run_case fedora:latest rpm "$(basename "$rpm")"
echo "all package container tests passed"
