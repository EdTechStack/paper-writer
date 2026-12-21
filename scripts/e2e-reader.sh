#!/usr/bin/env bash
# End-to-end test of reader text highlighting (issue 3b §B2) in the real app:
# native mouse drags over a real PDF page (see ui/src/features/reader/e2e.ts).
# Exit code 0 = PASS. The window must be on screen (it is shown automatically).
#
#   scripts/e2e-reader.sh
#   TW_DEV_PORT=1482 scripts/e2e-reader.sh
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
"$root/scripts/vite.sh"
out="$(mktemp)"
set +e
timeout 120 "$root/scripts/dev.sh" --screen 02A-e2e --fresh >"$out" 2>&1
code=$?
set -e
grep -E "^e2e:|^(ok  |FAIL) |panicked|\[e2e\]" "$out" || tail -20 "$out"
rm -f "$out"
exit "$code"
