#!/usr/bin/env bash
# Build every component locally and write an UNSIGNED dev manifest with
# correct sha256 values and file:// URLs (Issue 1 §5.1):
#
#   components/build-dev.sh            # release-engine profile (fat LTO, ~4 min cold)
#   TW_ENGINE_PROFILE=dev components/build-dev.sh   # faster, unoptimized engine
#
# Then run the app (or tests) with
#   TW_COMPONENTS_MANIFEST=file://$PWD/components/dist/dev-manifest.json
# Dev manifests (`"dev": true`) skip signature checks only when loaded through
# TW_COMPONENTS_MANIFEST in debug builds (or with TW_ALLOW_UNSIGNED_DEV=1).
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

export PATH="$HOME/.cargo/bin:$PATH"
dist="$COMPONENTS_ROOT/dist"
mkdir -p "$dist"
profile="${TW_ENGINE_PROFILE:-release-engine}"
command -v zstd >/dev/null || die "zstd is required (brew install zstd)"

# 1. Engine
log "build tw-typst-engine ($profile)"
(cd "$REPO_ROOT" && cargo build -q -p typst-engine --profile "$profile")
target_dir="$(cd "$REPO_ROOT" && cargo metadata --format-version 1 --no-deps | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' | tr -d '\r')"
profile_dir="$profile"; [ "$profile" = "dev" ] && profile_dir=debug
exe=""; [ "$TW_OS" = windows ] && exe=.exe
bin="$target_dir/$profile_dir/tw-typst-engine$exe"
[ -x "$bin" ] || die "engine binary not found at $bin"
typst_version="$("$bin" --version | tr -d '\r' | sed -E 's/.*typst ([0-9.]+).*/\1/')"
host="$(rustc -vV | sed -n 's/^host: //p')"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
cp "$bin" "$stage/tw-typst-engine$exe"
rm -f "$dist"/tw-typst-engine-*.tar.zst*
pack "$stage" "$dist/tw-typst-engine-$typst_version-$host.tar.zst"
log "engine binary: $(du -h "$bin" | cut -f1) ($bin)"

# 2. TeX Live (cached by input hash), fonts, styles, template, spelling dictionaries
if [ "$TW_OS" = mac ]; then "$COMPONENTS_ROOT/lib/pack-tex.sh" "$dist"; else log "tex: no pack for $TW_OS yet"; fi
"$COMPONENTS_ROOT/lib/pack-fonts.sh" "$dist"
"$COMPONENTS_ROOT/lib/pack-styles.sh" "$dist"
rm -f "$dist"/template-uni-ms-thesis-*.tar.zst*
"$COMPONENTS_ROOT/lib/pack-template-uni-ms.sh" "$dist"
"$COMPONENTS_ROOT/lib/pack-dicts.sh" "$dist"

# 3. Dev manifest (unsigned, file:// URLs). make-manifest.py needs Python ≥ 3.11 (tomllib).
py=python3
for c in python3.13 python3.12 python3.11; do command -v "$c" >/dev/null && { py="$c"; break; }; done
"$py" -I "$COMPONENTS_ROOT/lib/make-manifest.py" \
  --dist "$dist" --base-url "$(file_url "$dist")/" --out "$dist/dev-manifest.json" --dev

log "done. export TW_COMPONENTS_MANIFEST=$(file_url "$dist")/dev-manifest.json"
