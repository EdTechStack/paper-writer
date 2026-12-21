#!/usr/bin/env bash
# Kill loop (Issue 5 §5): SIGKILL a process that is journaling edits, 50 times,
# and replay the crash journal after every kill. Zero lost edits is the pass
# condition. The child process appends one journal batch, then records it as
# "applied"; only after that may the parent kill it.
#
#   scripts/kill-loop.sh            # 50 iterations (the release check)
#   TW_KILL_ITERATIONS=3 scripts/kill-loop.sh
#
# The same test (`services::write::journal::tests::kill_loop_no_data_loss`)
# runs 3 iterations by default under `cargo test`.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
iterations="${TW_KILL_ITERATIONS:-50}"
cd "$root"
# Shared CARGO_TARGET_DIR with parallel worktrees: a stale tw-core artifact can
# shadow this branch's error/recovery API. Touching forces a rebuild of ours.
touch crates/core/src/lib.rs
out="$(mktemp)"
set +e
TW_KILL_ITERATIONS="$iterations" cargo test -q -p app \
  services::write::journal::tests::kill_loop_no_data_loss -- --exact --nocapture >"$out" 2>&1
code=$?
set -e
grep -E "^test |test result:|panicked|iteration [0-9]+" "$out" || tail -30 "$out"
rm -f "$out"
if [ "$code" -eq 0 ]; then
  echo "kill-loop: $iterations/$iterations iterations recovered without data loss"
fi
exit "$code"
