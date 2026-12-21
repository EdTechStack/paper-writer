#!/usr/bin/env bash
# Build the UI font subsets (overview §7.2) into ui/public/fonts/.
#
#   ui/scripts/subset-fonts.sh
#
# Downloads the pinned upstream releases (cached in ~/.cache/paper-writer/fonts),
# installs fonttools + brotli into a private venv if needed, and writes woff2
# subsets: Latin + Latin-1 + Latin Extended-A/B + general punctuation + arrows +
# the macOS key symbols (⌘ ⌥ ⇧ ⌃ ↩ ⎋ ⌫). The outputs and OFL licenses are
# committed; re-run only when bumping a font version or the unicode set.
set -euo pipefail

ui="$(cd "$(dirname "$0")/.." && pwd)"
out="$ui/public/fonts"
cache="${XDG_CACHE_HOME:-$HOME/.cache}/paper-writer/fonts"
venv="$cache/venv"
mkdir -p "$out" "$cache"

JB_VER="2.304"
LIB_VER="7.051"
# DM Sans (UI font): variable opsz + wght from google/fonts, pinned commit.
DM_REV="a3ce071dcb9e6fee84b92523b8064a9eee8742ad"

if [ ! -x "$venv/bin/pyftsubset" ]; then
  python3 -m venv "$venv"
  "$venv/bin/pip" install -q "fonttools[woff]==4.*" brotli
fi

fetch() { # url dest
  if [ ! -f "$2" ]; then
    curl -fsSL "$1" -o "$2.part"
    mv "$2.part" "$2"
  fi
}

fetch "https://github.com/JetBrains/JetBrainsMono/releases/download/v$JB_VER/JetBrainsMono-$JB_VER.zip" "$cache/jbmono-$JB_VER.zip"
fetch "https://github.com/alerque/libertinus/releases/download/v$LIB_VER/Libertinus-$LIB_VER.zip" "$cache/libertinus-$LIB_VER.zip"
DM="https://raw.githubusercontent.com/google/fonts/$DM_REV/ofl/dmsans"
fetch "$DM/DMSans%5Bopsz,wght%5D.ttf" "$cache/DMSans-$DM_REV.ttf"
fetch "$DM/DMSans-Italic%5Bopsz,wght%5D.ttf" "$cache/DMSans-Italic-$DM_REV.ttf"
fetch "$DM/OFL.txt" "$cache/DMSans-OFL-$DM_REV.txt"

src="$cache/src"
rm -rf "$src" && mkdir -p "$src"
unzip -q -o "$cache/jbmono-$JB_VER.zip" -d "$src/jb"
unzip -q -o "$cache/libertinus-$LIB_VER.zip" -d "$src"

J="$src/jb/fonts/ttf"
L="$src/Libertinus-$LIB_VER/static/OTF"

# Latin, Latin-1, Latin Ext-A/B, spacing modifiers, general punctuation, super/subscripts,
# currency (€), letterlike (№ ™), arrows (← ↑ → ↓ ↩ ⇧), math (− ≈ ≤ ≥ ×), misc technical
# (⌃ ⌘ ⌥ ⌫ ⎋), check marks (✓ ✗), dotted circle for combining marks.
UNICODES="U+0020-007E,U+00A0-024F,U+02B0-02FF,U+0300-036F,U+2000-206F,U+2070-209F,U+20AC,U+2100-214F,U+2190-21FF,U+2212,U+2215,U+2248,U+2260,U+2264-2265,U+2303,U+2318,U+2325,U+2326,U+232B,U+238B,U+2713,U+2717,U+25CC"

subset() { # in out [extra features]
  "$venv/bin/pyftsubset" "$1" \
    --unicodes="$UNICODES" \
    --flavor=woff2 \
    --layout-features+="${3:-}" \
    --desubroutinize \
    --no-hinting \
    --output-file="$out/$2"
}

subset "$cache/DMSans-$DM_REV.ttf" DMSans.woff2 "tnum,lnum"
subset "$cache/DMSans-Italic-$DM_REV.ttf" DMSans-Italic.woff2 "tnum,lnum"
subset "$J/JetBrainsMono-Regular.ttf" JetBrainsMono-Regular.woff2 "zero"
subset "$J/JetBrainsMono-Bold.ttf" JetBrainsMono-Bold.woff2 "zero"
subset "$J/JetBrainsMono-Italic.ttf" JetBrainsMono-Italic.woff2 "zero"
subset "$L/LibertinusSerif-Regular.otf" LibertinusSerif-Regular.woff2 "onum,lnum,tnum,smcp"
subset "$L/LibertinusSerif-Italic.otf" LibertinusSerif-Italic.woff2 "onum,lnum,tnum"
subset "$L/LibertinusSerif-Semibold.otf" LibertinusSerif-Semibold.woff2 "onum,lnum,tnum"
subset "$L/LibertinusSerif-Bold.otf" LibertinusSerif-Bold.woff2 "onum,lnum,tnum"

# Licenses (all SIL OFL 1.1) travel with the fonts.
cp "$src/jb/OFL.txt" "$out/LICENSE-JetBrainsMono.txt"
cp "$src/Libertinus-$LIB_VER/OFL.txt" "$out/LICENSE-LibertinusSerif.txt"
cp "$cache/DMSans-OFL-$DM_REV.txt" "$out/LICENSE-DMSans.txt"

printf 'DM Sans variable (google/fonts@%s)\nJetBrains Mono %s (JetBrains/JetBrainsMono)\nLibertinus %s (alerque/libertinus)\nSubset by ui/scripts/subset-fonts.sh\n' \
  "$DM_REV" "$JB_VER" "$LIB_VER" > "$out/VERSIONS.txt"

total=$(cat "$out"/*.woff2 | wc -c | tr -d ' ')
ls -l "$out"/*.woff2 | awk '{ printf "%8d  %s\n", $5, $NF }'
echo "total woff2 bytes: $total"
