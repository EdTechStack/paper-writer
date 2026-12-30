#!/usr/bin/env bash
# Build `template-uni-ms-thesis-<version>.tar.zst` (Issue 1 §6.2):
# fetch upstream at the pinned commit, apply patches (fail if one doesn't
# apply), copy adapter + scaffold + licenses, REMOVE the university logo.
# Usage: pack-template-uni-ms.sh <dist-dir>
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

dist="${1:?dist dir}"
tpl="$REPO_ROOT/templates/uni-ms-thesis"
version="$(upstream_val VERSION)+$(upstream_val ADAPTER)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

"$tpl/fetch-upstream.sh" "$tpl/.upstream" >&2

# Patch a copy of the pristine upstream tree.
mkdir -p "$work/patched"
cp -R "$tpl/.upstream/0.1.0" "$work/patched/0.1.0"
for p in "$tpl"/patches/*.patch; do
  log "apply $(basename "$p")"
  patch -d "$work/patched" -p1 --forward --batch --silent < "$p" || die "patch $(basename "$p") does not apply"
done
if find "$work/patched" -name '*.rej' -o -name '*.orig' | grep -q .; then
  die "patch rejects left behind"
fi

pkg="$work/pkg"
mkdir -p "$pkg/src" "$pkg/assets" "$pkg/extras"
cp "$work/patched/0.1.0/src/"*.typ "$pkg/src/"
# The official logo is not redistributed (downloaded at install time as an extra).
rm -f "$pkg/src/"*.svg
cp "$tpl"/adapter/*.typ "$tpl/adapter/template.toml" "$pkg/"
cp "$tpl/adapter/placeholder-logo.svg" "$pkg/assets/placeholder-logo.svg"
cp -R "$tpl/scaffold" "$pkg/scaffold"
# The sample document (PDF, JSON) is only needed inside the app.
mkdir -p "$pkg/previews" && cp "$tpl/adapter/previews/"*.png "$pkg/previews/"
cp "$tpl/LICENSE-upstream.md" "$pkg/LICENSE-upstream.md"
cat > "$pkg/typst.toml" <<EOF
[package]
name = "uni-ms-thesis"
version = "$(upstream_val VERSION)"
entrypoint = "lib.typ"
authors = ["Florian Bohlken", "Paper Writer adapter"]
license = "MIT"
description = "Unofficial University of Münster thesis template (expose, bachelor, master), packaged for Paper Writer ($version)."
EOF

grep -q "version = \"$version\"" "$pkg/template.toml" || die "adapter/template.toml version != $version (UPSTREAM)"
find "$pkg" -iname '*logo_universit*' | grep -q . && die "university logo must not be packaged"

pack "$pkg" "$dist/template-uni-ms-thesis-$version.tar.zst"
