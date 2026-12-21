#!/usr/bin/env bash
# Build `styles-csl-<n>.tar.zst`: CSL styles beyond hayagriva's built-ins
# (plus copies of common ones so projects can pin them), CC BY-SA 3.0.
# Usage: pack-styles.sh <dist-dir>
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/sources.sh"

dist="${1:?dist dir}"
cache="$dist/cache/csl-$CSL_COMMIT"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$cache" "$work/styles"

for s in $CSL_STYLES; do
  if [ ! -f "$cache/$s.csl" ]; then
    log "download $s.csl"
    curl -sSfL --retry 3 -o "$cache/$s.csl.part" \
      "https://raw.githubusercontent.com/citation-style-language/styles/$CSL_COMMIT/$s.csl"
    mv "$cache/$s.csl.part" "$cache/$s.csl"
  fi
  grep -q "<style" "$cache/$s.csl" || die "$s.csl is not a CSL style"
  cp "$cache/$s.csl" "$work/styles/"
done

cat > "$work/styles/README.md" <<EOF
# Citation styles (Paper Writer component \`styles-csl\`)

CSL styles from https://github.com/citation-style-language/styles at commit
$CSL_COMMIT, licensed under the Creative Commons Attribution-ShareAlike 3.0
Unported license (https://creativecommons.org/licenses/by-sa/3.0/). Authors and
contributors are listed in each style's \`<info>\` block.
EOF

pack "$work/styles" "$dist/styles-csl-$STYLES_VERSION.tar.zst"
