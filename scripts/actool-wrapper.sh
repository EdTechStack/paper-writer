#!/bin/sh
# Writes an `actool` into <dir> that runs Xcode's actool with stdin = /dev/null,
# and prints <dir> (for $GITHUB_PATH or PATH). The Tauri CLI starts actool
# without fd 0; Xcode 27's actool then fails with "Bad file descriptor" and the
# bundle gets no Assets.car (crates/app/icons/src/README.md).
#   CI:    scripts/actool-wrapper.sh "$RUNNER_TEMP/actool-bin" >> "$GITHUB_PATH"
#   Local: PATH="$(scripts/actool-wrapper.sh .context/tmp/actool-bin):$PATH" …
set -eu
dir="${1:?usage: scripts/actool-wrapper.sh <dir>}"
real="$(xcrun --find actool)"
mkdir -p "$dir"
printf '#!/bin/sh\nexec "%s" "$@" </dev/null\n' "$real" >"$dir/actool"
chmod +x "$dir/actool"
(cd "$dir" && pwd)
