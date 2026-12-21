#!/usr/bin/env bash
# Clone the pinned upstream commit of github.com/Flibbo/uni-ms-tt into
# `.upstream/` (or the directory given as $1; not `upstream/`, which collides
# with the `UPSTREAM` pin file on case-insensitive file systems) and verify the commit sha.
# Used by components/build-dev.sh and .github/workflows/release-components.yml.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
val() { grep -E "^$1=" "$here/UPSTREAM" | head -1 | cut -d= -f2-; }

repo="$(val REPO)"
commit="$(val COMMIT)"
dest="${1:-$here/.upstream}"

if [ -d "$dest/.git" ] \
  && [ "$(git -C "$dest" rev-parse HEAD 2>/dev/null)" = "$commit" ] \
  && git -C "$dest" diff --quiet; then
  echo "upstream already at $commit ($dest)"
  exit 0
fi

rm -rf "$dest"
mkdir -p "$dest"
git -C "$dest" init -q
git -C "$dest" remote add origin "$repo"
git -C "$dest" fetch -q --depth 1 origin "$commit"
git -C "$dest" -c advice.detachedHead=false checkout -q FETCH_HEAD

actual="$(git -C "$dest" rev-parse HEAD)"
if [ "$actual" != "$commit" ]; then
  echo "error: upstream commit mismatch: expected $commit, got $actual" >&2
  exit 1
fi
echo "fetched $repo @ $commit into $dest"
