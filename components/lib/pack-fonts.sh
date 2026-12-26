#!/usr/bin/env bash
# Build `fonts-thesis-<n>.tar.zst`: Libertinus, New Computer Modern (+ Math,
# + Sans, + Mono) and FreeMono, each with its license file.
# Usage: pack-fonts.sh <dist-dir>
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/sources.sh"

dist="${1:?dist dir}"
cache="$dist/cache"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fetch "$LIBERTINUS_URL" "$cache/Libertinus-7.051.zip" "$LIBERTINUS_SHA256"
fetch "$NCM_URL" "$cache/newcomputermodern.zip" "$NCM_SHA256"
fetch "$FREEFONT_URL" "$cache/freefont-otf-20120503.tar.gz" "$FREEFONT_SHA256"

# Extract each archive into its own fresh directory.
mkdir -p "$work/x/lib" "$work/x/ncm" "$work/x/free"
python3 -I -m zipfile -e "$cache/Libertinus-7.051.zip" "$work/x/lib" # Git Bash has no unzip
python3 -I -m zipfile -e "$cache/newcomputermodern.zip" "$work/x/ncm"
tar -xzf "$cache/freefont-otf-20120503.tar.gz" -C "$work/x/free"

out="$work/fonts"
mkdir -p "$out/libertinus" "$out/newcomputermodern" "$out/freefont"

lib="$work/x/lib/Libertinus-7.051"
for f in Serif-Regular Serif-Italic Serif-Bold Serif-BoldItalic Serif-Semibold Serif-SemiboldItalic \
         Sans-Regular Sans-Italic Sans-Bold Math-Regular Mono-Regular; do
  cp "$lib/static/OTF/Libertinus$f.otf" "$out/libertinus/"
done
cp "$lib/OFL.txt" "$out/libertinus/LICENSE-OFL.txt"

ncm="$work/x/ncm/newcomputermodern"
for f in NewCM10-Regular NewCM10-Italic NewCM10-Bold NewCM10-BoldItalic NewCM10-Book NewCM10-BookItalic \
         NewCMSans10-Regular NewCMSans10-Oblique NewCMSans10-Bold NewCMSans10-BoldOblique \
         NewCMSans10-Book NewCMSans10-BookOblique NewCMMath-Regular NewCMMath-Book NewCMMono10-Regular; do
  cp "$ncm/otf/$f.otf" "$out/newcomputermodern/"
done
cp "$ncm/License.txt" "$out/newcomputermodern/LICENSE-GUST.txt"
cp "$ncm/README" "$out/newcomputermodern/README"

free="$work/x/free/freefont-20120503"
for f in FreeMono FreeMonoBold FreeMonoOblique FreeMonoBoldOblique; do
  cp "$free/$f.otf" "$out/freefont/"
done
cp "$free/COPYING" "$out/freefont/LICENSE-GPL3.txt"
cp "$free/README" "$out/freefont/README"

cat > "$out/README.md" <<'EOF'
# Thesis fonts (Paper Writer component `fonts-thesis`)

| Family | Source | License |
|---|---|---|
| Libertinus Serif / Sans / Math / Mono 7.051 | https://github.com/alerque/libertinus | SIL Open Font License 1.1 (`libertinus/LICENSE-OFL.txt`) |
| New Computer Modern (+ Sans, Math, Mono) | https://ctan.org/pkg/newcomputermodern | GUST Font License (`newcomputermodern/LICENSE-GUST.txt`) |
| FreeMono (GNU FreeFont 20120503) | https://www.gnu.org/software/freefont/ | GPLv3 with font exception (`freefont/LICENSE-GPL3.txt`) |
EOF

pack "$out" "$dist/fonts-thesis-$FONTS_VERSION.tar.zst"
