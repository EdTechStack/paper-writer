#!/usr/bin/env bash
# Build `tex-<year>-<target>.tar.zst` for the system it runs on (Issue 6 §3.1):
# the pinned TinyTeX release + the thesis package set installed with tlmgr,
# `tlpdb-files.json`, and every symlink resolved (the components unpacker never
# creates symlinks). One archive serves both Macs (`bin/universal-darwin` = arm64 +
# x86_64) and one serves both kinds of PC; make-manifest.py lists it for both targets.
# Linux builds one archive per architecture (host `uname -m`: x86_64 or aarch64),
# with TeX's own `bin/x86_64-linux` or `bin/aarch64-linux` binaries.
# On Windows run it in Git Bash (needs `7z` and `zstd`); Linux needs Perl for tlmgr.
#
# Cached by the hash of this script + `sources.sh` + the pinned inputs, so
# `components/build-dev.sh` does not repack 400 MB on every run.
#
# Usage: pack-tex.sh <dist-dir>
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
source "$(dirname "${BASH_SOURCE[0]}")/sources.sh"

dist="${1:?dist dir}"
cache="$dist/cache"
bin_arch=""
case "$TW_OS" in
  mac) target=universal-apple-darwin tinytex="$TINYTEX_MAC" tinytex_sha256="$TINYTEX_MAC_SHA256" ;;
  windows) target=x86_64-pc-windows-msvc tinytex="$TINYTEX_WINDOWS" tinytex_sha256="$TINYTEX_WINDOWS_SHA256" ;;
  linux)
    case "$(uname -m)" in
      x86_64)
        target=x86_64-unknown-linux-gnu tinytex="$TINYTEX_LINUX_X86_64"
        tinytex_sha256="$TINYTEX_LINUX_X86_64_SHA256" bin_arch=x86_64-linux ;;
      aarch64 | arm64)
        target=aarch64-unknown-linux-gnu tinytex="$TINYTEX_LINUX_AARCH64"
        tinytex_sha256="$TINYTEX_LINUX_AARCH64_SHA256" bin_arch=aarch64-linux ;;
      *) die "no TeX pack for Linux architecture $(uname -m)" ;;
    esac
    ;;
  *) die "no TeX pack for $TW_OS" ;;
esac
out="$dist/tex-$TEXLIVE_VERSION-$target.tar.zst"
stamp="$dist/.cache/tex-$TEXLIVE_VERSION-$target.sha256"

input_hash() {
  {
    printf 'url=%s\nsha=%s\nversion=%s\nmirror=%s\npackages=%s\n' \
      "$TINYTEX_BASE/$tinytex" "$tinytex_sha256" "$TEXLIVE_VERSION" "$TEX_CTAN_MIRROR" "$TEXLIVE_PACKAGES"
    sha256 "$COMPONENTS_ROOT/lib/pack-tex.sh"
    sha256 "$COMPONENTS_ROOT/lib/sources.sh"
  } | sha256 -
}
want="$(input_hash)"
if [ -f "$out" ] && [ -f "$stamp" ] && [ "$(cat "$stamp")" = "$want" ]; then
  log "tex: cached $(basename "$out")"
  exit 0
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fetch "$TINYTEX_BASE/$tinytex" "$cache/$tinytex" "$tinytex_sha256"

if [ "$TW_OS" = linux ]; then
  command -v perl >/dev/null || die "tlmgr needs Perl; install perl (sudo apt install perl or sudo dnf install perl)"
fi

log "extract $tinytex"
case "$TW_OS" in
  windows) 7z x -y -bso0 -bsp0 "-o$(cygpath -w "$work")" "$(cygpath -w "$cache/$tinytex")" ;; # self-extracting 7z
  *) tar -xJf "$cache/$tinytex" -C "$work" ;;
esac
if [ "$TW_OS" = linux ]; then root="$work/.TinyTeX"; else root="$work/TinyTeX"; fi
[ -f "$root/release-texlive.txt" ] || die "TinyTeX archive has no release-texlive.txt"
grep -q "version $TEXLIVE_VERSION" "$root/release-texlive.txt" || die "expected TeX Live $TEXLIVE_VERSION"

case "$TW_OS" in
  windows) bin="$root/bin/windows" tlmgr=tlmgr.bat ;;
  linux) bin="$root/bin/$bin_arch" tlmgr=tlmgr ;;
  *) bin="$root/bin/universal-darwin" tlmgr=tlmgr ;;
esac
[ -e "$bin/$tlmgr" ] || die "TinyTeX archive has no ${bin#"$root/"}/$tlmgr"

export PATH="$bin:$PATH"
# The mirror refuses installs with an outdated tlmgr once TeX Live has moved on
# since the TinyTeX snapshot.
log "tlmgr update --self"
"$bin/$tlmgr" --repository "$TEX_CTAN_MIRROR" update --self
log "tlmgr install thesis packages"
# shellcheck disable=SC2086
"$bin/$tlmgr" --repository "$TEX_CTAN_MIRROR" install $TEXLIVE_PACKAGES
"$bin/mktexlsr" >&2
# The Mac archive is offered to Apple silicon and Intel alike.
for exe in pdftex xetex luahbtex biber; do
  case "$TW_OS" in
    windows)
      [ -f "$bin/$exe.exe" ] || die "$exe.exe is missing"
      ;;
    linux)
      [ -x "$bin/$exe" ] || die "$bin/$exe is missing or not executable"
      ;;
    *)
      archs=" $(lipo -archs "$bin/$exe" 2>/dev/null || true) "
      for arch in arm64 x86_64; do
        case "$archs" in
          *" $arch "*) ;;
          *) die "$bin/$exe lacks $arch (has:$archs); the archive must serve both Macs" ;;
        esac
      done
      ;;
  esac
done
log "rebuild formats"
# fmtutil exits 1 when a format for an engine we do not ship is missing; check
# the three formats this component promises instead.
"$bin/fmtutil-sys" --byfmt pdflatex --byfmt xelatex --byfmt lualatex >&2 || true
for fmt in pdflatex xelatex lualatex; do
  find "$root/texmf-var/web2c" -name "$fmt.fmt" | grep -q . || die "format $fmt.fmt was not built"
done
"$bin/updmap-sys" >/dev/null 2>&1 || log "warning: updmap-sys failed (font maps stay as shipped)"
"$bin/mktexlsr" >&2

log "index file → package"
"$bin/$tlmgr" info --json --all --only-installed > "$work/tlpdb.json"
python3 - "$work/tlpdb.json" "$root/tlpdb-files.json" "$TEXLIVE_VERSION" <<'PY'
import json, os, sys

src, out, year = sys.argv[1], sys.argv[2], sys.argv[3]
with open(src, encoding="utf-8") as f:
    packages = json.load(f)
files = {}
for pkg in sorted(packages, key=lambda p: p.get("name") or ""):
    name = pkg.get("name")
    if not name or "." in name:  # platform-specific `<pkg>.<arch>` helpers
        continue
    for path in pkg.get("runfiles") or []:
        files.setdefault(os.path.basename(path), name)
with open(out, "w", encoding="utf-8") as f:
    json.dump({"texlive": year, "files": dict(sorted(files.items()))}, f, ensure_ascii=False, separators=(",", ":"))
    f.write("\n")
print(f"indexed {len(files)} run files", file=sys.stderr)
PY

cat > "$root/README-paper-writer.md" <<'EOF'
# TeX Live for Paper Writer (component `tex`)

A TinyTeX-based TeX Live 2026 with pdfLaTeX, XeLaTeX, LuaLaTeX, biber, BibTeX,
makeindex, latexdiff, kpsewhich, tlmgr and the thesis package set.
Built from the pinned TinyTeX release in `components/lib/sources.sh`; TeX Live
itself is distributed under its own licenses (`LICENSE.TL`, `LICENSE.CTAN`).
`tlpdb-files.json` maps a missing `.sty`/`.cls` file to its TeX Live package.
EOF

# The component unpacker does not create symlinks: resolve them all now.
pkg="$work/pkg"
mkdir -p "$pkg"
cp -RL "$root/." "$pkg/"
rm -f "$pkg"/tlpkg/texlive.tlpdb.* "$pkg"/tlpkg/tlmgr.log
rm -rf "$pkg"/tlpkg/backups

pack "$pkg" "$out"
mkdir -p "$(dirname "$stamp")"
printf '%s\n' "$want" > "$stamp"
log "tex: $(du -h "$out" | cut -f1) archive, $(du -sh "$pkg" | cut -f1) installed"
