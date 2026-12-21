#!/usr/bin/env bash
# Run the app in dev mode. Starts Vite (port $TW_DEV_PORT, default 1420) if it is
# not already serving, then runs the debug binary with the given flags.
#
#   scripts/dev.sh --demo                       # interactive demo world
#   scripts/dev.sh --demo --onboarding          # review onboarding 11A–11G
#   scripts/dev.sh --screen 00B --snapshot .context/screens/00B.png   # PNG + quit
#
# Several worktrees in parallel: give each its own port, e.g. TW_DEV_PORT=1431.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
port="${TW_DEV_PORT:-1420}"
export TW_DEV_PORT="$port"
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
"$root/scripts/vite.sh"
cd "$root"
exec cargo run -q -p app --bin paper-writer -- "$@"
