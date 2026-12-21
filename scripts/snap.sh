#!/usr/bin/env bash
# Snapshot one or more deep-link screens of the running app (real WebKit render,
# 1520×930 CSS px = the design's window frame) into .context/screens/<dir>/.
#
#   scripts/snap.sh 00B 00C 11A          # → .context/screens/issue-2/00B.png …
#   SNAP_DIR=.context/screens/tmp scripts/snap.sh 00B
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
dir="${SNAP_DIR:-$root/.context/screens/issue-2}"
"$root/scripts/vite.sh"  # outside the pipe below, so it never holds the pipe open
for s in "$@"; do
  timeout 90 "$root/scripts/dev.sh" --screen "$s" --snapshot "$dir/$s.png" 2>&1 | grep -E "^snapshot|error|panicked" || true
done
