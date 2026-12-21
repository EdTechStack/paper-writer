#!/usr/bin/env bash
# Start or resume one opencode worker (OpenCode Go, DeepSeek V4.1 Flash, high).
#
#   launch.sh <run-dir> <slice>                    # fresh: caveman + prompts/<slice>.md + worker-common.md
#   launch.sh <run-dir> <slice> <session> <msg>    # resume <session> with message file <msg>
#
# <run-dir> holds env.sh, slices.tsv (slice<TAB>port<TAB>worktree), prompts/, logs/, mon/.
# Start it detached (nohup … &) so it outlives the calling shell.
set -euo pipefail
run=$(cd "$1" && pwd); slice=$2; ses=${3:-}; msg=${4:-}
# Resolve the message file before `cd "$dir"` below (a relative path would read nothing).
[ -n "$msg" ] && msg=$(cd "$(dirname "$msg")" && pwd)/$(basename "$msg")
skill=$(cd "$(dirname "$0")/.." && pwd)
# env.sh exports ISSUE LEAD BRIEF CARGO_TARGET_DIR TW_COMPONENTS_MANIFEST, optional TW_ENGINE_BIN TW_MODEL.
source "$run/env.sh"
read -r port dir < <(awk -F'\t' -v s="$slice" '$1==s {print $2, $3}' "$run/slices.tsv") || true
[ -n "${dir:-}" ] || { echo "slice '$slice' not in $run/slices.tsv" >&2; exit 1; }
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
export TW_DEV_PORT=$port TW_DEMO_DIR=/tmp/tw-demo-$ISSUE-$slice
model=${TW_MODEL:-opencode-go/deepseek-v4.1-flash#high}
mkdir -p "$run/mon" "$run/logs"
log=$run/logs/$slice.log
sub() { sed -e "s|<slice>|$slice|g" -e "s|<issue>|$ISSUE|g" -e "s|<lead>|$LEAD|g" \
            -e "s|<brief>|$BRIEF|g" -e "s|<port>|$port|g" "$@"; }

cd "$dir"
echo $$ > "$run/mon/$slice.pid"   # exec keeps the pid
rm -f "$run/mon/$slice.done"       # a resumed worker is watched again by sup.py
# Marker: sup.py only reads steps after the last launch (a resumed log ends with the old "stop").
echo '{"type":"tw_launch"}' >>"$log"
if [ -n "$ses" ]; then
  exec opencode run --auto -m "$model" --format json -s "$ses" "$(sub "$msg")" >>"$log" 2>&1
fi

# Caveman rules (Claude plugin, not visible to opencode) go first, frontmatter stripped.
cave=$(ls -t "$HOME"/.claude/plugins/cache/*/caveman/*/skills/caveman/SKILL.md 2>/dev/null | head -1 || true)
prompt=$( { [ -n "$cave" ] && awk 'n>=2 {print} /^---$/ {n++}' "$cave"; echo; sub "$run/prompts/$slice.md"; echo; sub "$skill/worker-common.md"; } )
exec opencode run --auto -m "$model" --format json --title "$ISSUE $slice" "$prompt" >>"$log" 2>&1
