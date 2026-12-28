#!/usr/bin/env bash
# Build app packages with the browser extension inside (<resource_dir>/extension).
# Usage: scripts/tauri-build.sh [tauri build arguments…]
# Every packaging path goes through here (Mac, Windows, Linux, update proof).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

"$root/scripts/build-extension.sh"
exec ./ui/node_modules/.bin/tauri build --config "$root/crates/app/tauri.extension.conf.json" "$@"
