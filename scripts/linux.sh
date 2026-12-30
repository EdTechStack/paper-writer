#!/usr/bin/env bash
# Run a command for this checkout in a Linux box (Docker, scripts/linux/Dockerfile).
#
#   scripts/linux.sh cargo test -p tw-core
#   scripts/linux.sh --gui target-command …     # with a virtual X11 screen, a window manager and D-Bus
#   scripts/linux.sh bash                       # look around (needs a terminal)
#
# The checkout is mounted at its own path. Everything built on Linux stays out of it: the target
# folder, vendor/, components/dist, ui/node_modules, ui/dist and the extension's node_modules and
# dist are Docker volumes of this checkout, so Mac and Linux builds never overwrite each other.
# Files the box must hand over go to `.context/`.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
image=paper-writer-linux
docker build -q -t "$image" "$root/scripts/linux" >/dev/null

name="tw-linux-$(printf '%s' "$root" | cksum | cut -d' ' -f1)"
common="$(cd "$root" && cd "$(git rev-parse --git-common-dir)" && pwd)"
args=(--rm --init -w "$root" -v "$root:$root" -v "$common:$common:ro"
  -v "$name-target:/target" -v tw-linux-cargo:/cargo -v tw-linux-pnpm:/pnpm
  -e "CARGO_BUILD_JOBS=${TW_LINUX_JOBS:-4}")
own=(/target /cargo /pnpm)
for dir in vendor components/dist ui/node_modules ui/dist extension/node_modules extension/dist; do
  mkdir -p "$root/$dir"
  args+=(-v "$name-${dir//\//-}:$root/$dir")
  own+=("$root/$dir")
done
for var in TW_COMPONENTS_MANIFEST TW_ENGINE_PROFILE TW_ENGINE_BIN TW_TEX_ROOT; do
  value="TW_LINUX_${var#TW_}"
  [ -n "${!value:-}" ] && args+=(-e "$var=${!value}")
done
[ -t 0 ] && [ -t 1 ] && args+=(-it)

# New volumes belong to root.
docker run --rm -u root "${args[@]:1}" "$image" chown dev:dev "${own[@]}"

if [ "${1:-}" = --gui ]; then
  shift
  exec docker run "${args[@]}" "$image" xvfb-run -a -s "-screen 0 1920x1200x24" \
    dbus-run-session -- sh -c 'openbox >/dev/null 2>&1 & exec "$@"' sh "$@"
fi
exec docker run "${args[@]}" "$image" "$@"
