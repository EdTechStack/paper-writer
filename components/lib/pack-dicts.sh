#!/usr/bin/env bash
# Build `dict-<lang>-<n>.tar.zst` for every dictionary in `$DICTS` (sources.sh).
# Archive layout = install layout `<components>/dicts/<lang>/`:
#   <lang>.aff, <lang>.dic, LICENSE, README.md
# Usage: pack-dicts.sh <dist-dir>
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/sources.sh"

dist="${1:?dist dir}"
cache="$dist/cache/dicts-$DICTS_COMMIT"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
base="https://raw.githubusercontent.com/wooorm/dictionaries/$DICTS_COMMIT/dictionaries"

rm -f "$dist"/dict-*.tar.zst*
for spec in $DICTS; do
  IFS=: read -r lang dir aff_sha dic_sha lic_sha <<<"$spec"
  fetch "$base/$dir/index.aff" "$cache/$dir/index.aff" "$aff_sha"
  fetch "$base/$dir/index.dic" "$cache/$dir/index.dic" "$dic_sha"
  fetch "$base/$dir/license" "$cache/$dir/license" "$lic_sha"
  grep -q "^SET UTF-8" "$cache/$dir/index.aff" || die "$lang: expected a UTF-8 .aff"

  out="$work/$lang"
  mkdir -p "$out"
  cp "$cache/$dir/index.aff" "$out/$lang.aff"
  cp "$cache/$dir/index.dic" "$out/$lang.dic"
  cp "$cache/$dir/license" "$out/LICENSE"
  case "$lang" in
    en_US) what="Hunspell en_US (SCOWL), MIT/BSD-style license";;
    de_DE) what="igerman98 by Björn Jacke, GPL-2.0 or GPL-3.0";;
    *) what="see LICENSE";;
  esac
  cat > "$out/README.md" <<README
# Spelling dictionary $lang (Paper Writer component \`dict:$lang\`)

Hunspell dictionary from https://github.com/wooorm/dictionaries at commit
$DICTS_COMMIT (\`dictionaries/$dir/\`), redistributed unmodified.
Source and license: $what (full text in \`LICENSE\`).
README
  pack "$out" "$dist/dict-$lang-$DICTS_VERSION.tar.zst"
done
