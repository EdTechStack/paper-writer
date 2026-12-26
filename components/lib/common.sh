# Shared helpers for components/build-dev.sh and the release workflow.
# shellcheck shell=bash

COMPONENTS_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(cd "$COMPONENTS_ROOT/.." && pwd)"

# mac, linux or windows (Git Bash on the CI runners).
case "$(uname -s)" in
  Darwin) TW_OS=mac ;;
  MINGW* | MSYS*) TW_OS=windows ;;
  *) TW_OS=linux ;;
esac

# file_url <absolute path>: `file:///Users/…` or `file:///D:/…`.
file_url() {
  if [ "$TW_OS" = windows ]; then printf 'file:///%s' "$(cygpath -m "$1")"; else printf 'file://%s' "$1"; fi
}

log() { printf '\033[1m==>\033[0m %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

# Git Bash has only `sha256sum`, older macOS only `shasum`.
sha256() { { sha256sum "$1" 2>/dev/null || shasum -a 256 "$1"; } | cut -d' ' -f1; }

# fetch <url> <dest> <sha256>: download once into the cache and verify.
# A mismatch fails when TW_STRICT_SOURCES=1 (CI), otherwise warns (CTAN
# mirrors re-publish newcomputermodern.zip when it is updated).
fetch() {
  local url="$1" dest="$2" want="$3"
  if [ ! -f "$dest" ]; then
    log "download $url"
    mkdir -p "$(dirname "$dest")"
    # mirrors.ctan.org sends every request to another mirror, so a retry also helps
    # against a mirror with a broken certificate. The sha256 below checks the content.
    curl -sSfL --retry 5 --retry-delay 2 --retry-all-errors -o "$dest.part" "$url"
    mv "$dest.part" "$dest"
  fi
  local got
  got="$(sha256 "$dest")"
  if [ "$got" != "$want" ]; then
    if [ "${TW_STRICT_SOURCES:-0}" = "1" ]; then
      die "sha256 mismatch for $url: expected $want, got $got"
    fi
    log "warning: sha256 of $(basename "$dest") changed upstream ($got); update the pin in components/lib/sources.sh"
  fi
}

# pack <staging-dir> <out.tar.zst>: deterministic-ish tar.zst without macOS
# metadata files; writes <out>.installed with the unpacked size in bytes.
pack() {
  local src="$1" out="$2"
  mkdir -p "$(dirname "$out")"
  rm -f "$out"
  (cd "$src" && COPYFILE_DISABLE=1 tar --no-mac-metadata -cf - . 2>/dev/null || COPYFILE_DISABLE=1 tar -cf - .) \
    | zstd -q -19 -T0 -o "$out"
  du -sk "$src" | awk '{ print $1 * 1024 }' > "$out.installed"
  log "packed $(basename "$out") ($(du -h "$out" | cut -f1))"
}

upstream_val() { grep -E "^$1=" "$REPO_ROOT/templates/uni-ms-thesis/UPSTREAM" | head -1 | cut -d= -f2-; }
