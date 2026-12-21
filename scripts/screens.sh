#!/usr/bin/env bash
# Design harness (Issue 5 §1.1): snapshot every deep link, export the matching
# Paper "Window" frame, and compute a DSSIM score per screen.
#
#   scripts/screens.sh                     # every artboard with a deep link
#   scripts/screens.sh 01A 03A 05B         # selected screens
#   scripts/screens.sh --a11y 01A 03A      # also axe + AX tree per screen
#   scripts/screens.sh --refresh-paper     # re-export all Paper references
#   scripts/screens.sh --rebuild           # rebuild screen-diff + paper-writer
#   scripts/screens.sh --list              # print runnable codes
#
# Writes .context/screens/05/{report.html,report.json,actual/,paper/,diff/,a11y/,logs/}.
# A fresh TW_DEMO_DIR per screen keeps the seeded world deterministic.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
out="${SCREENS_OUT:-$root/.context/screens/05}"
artboards="$root/scripts/screens/artboards.tsv"
pending="$root/scripts/screens/pending.txt"
exceptions="$root/scripts/screens/exceptions.toml"
paper_file="${TW_PAPER_FILE:-01M6KMWEXRH83MJCS6E719RBDK}"
paper_py="$root/.claude/skills/orchestrate-issue/scripts/paper.py"
a11y=0
refresh_paper=0
no_paper=0
list_only=0
rebuild=0
codes=()

usage() { sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
  case "$1" in
    --a11y) a11y=1 ;;
    --refresh-paper) refresh_paper=1 ;;
    --no-paper) no_paper=1 ;;
    --list) list_only=1 ;;
    --rebuild) rebuild=1 ;;
    -h|--help) usage; exit 0 ;;
    -*) echo "screens: unknown flag $1" >&2; usage >&2; exit 2 ;;
    *) codes+=("$1") ;;
  esac
  shift
done

[ -f "$artboards" ] || { echo "screens: missing $artboards" >&2; exit 2; }

# Artboard code -> deep link code (only 11F′ differs: the app calls it 11F-browser).
screen_code() {
  case "$1" in
    "11F′") echo "11F-browser" ;;
    *) echo "$1" ;;
  esac
}

# Extra CLI flags a deep link needs to reach the design's state.
screen_args() {
  case "$1" in
    03E) echo "--scenario compile-error" ;;
    03E-tex) echo "--scenario compile-error-tex" ;;
    03M) echo "--scenario install-package-tex" ;;
    03M-offline) echo "--scenario offline-package-tex" ;;
    *) echo "" ;;
  esac
}

is_pending() {
  [ -f "$pending" ] || return 1
  awk -F'\t' -v c="$1" '$1 == c { found = 1 } END { exit found ? 0 : 1 }' "$pending"
}

codes_from_tsv() {
  awk -F'\t' 'NF >= 4 && $1 !~ /^#/ { print $1 }' "$artboards"
}

run_codes=()
if [ ${#codes[@]} -gt 0 ]; then
  run_codes=("${codes[@]}")
else
  while IFS= read -r code; do
    is_pending "$code" && continue
    run_codes+=("$code")
  done < <(codes_from_tsv)
fi

if [ "$list_only" = 1 ]; then
  for code in "${run_codes[@]}"; do
    is_pending "$code" && mark=" (pending)" || mark=""
    printf '%s\t%s%s\n' "$code" "$(awk -F'\t' -v c="$code" '$1 == c { print $2 }' "$artboards")" "$mark"
  done
  exit 0
fi

mkdir -p "$out"/{actual,paper,diff,a11y,logs,tmp}

# One Vite server for the whole run; a server from another worktree serves the
# wrong UI, so say so loudly when the port is already taken.
port="${TW_DEV_PORT:-1420}"
if lsof -ti "tcp:$port" >/dev/null 2>&1; then
  echo "screens: port $port is already in use (pid $(lsof -ti "tcp:$port" | tr '\n' ' ')) — reusing it." >&2
  echo "screens: if that server belongs to another worktree, kill it first." >&2
fi
"$root/scripts/vite.sh"

# Build the tools once (shared target dir; never cargo clean). The binaries are
# copied to the report dir and run directly: a long `cargo bench` holding the
# build lock then cannot time out individual screenshots, and another slice's
# rebuild cannot swap the engine under a running pass. `--rebuild` refreshes.
if [ "$rebuild" = 1 ] || [ ! -x "$out/bin/screen-diff" ] || [ ! -x "$out/bin/paper-writer" ]; then
  (cd "$root" && source "$HOME/.cargo/env" 2>/dev/null || true; cargo build -q -p screen-diff --bin screen-diff -p app --bin paper-writer)
  mkdir -p "$out/bin"
  cp "${CARGO_TARGET_DIR:-$root/target}/debug/screen-diff" "$out/bin/screen-diff"
  cp "${CARGO_TARGET_DIR:-$root/target}/debug/paper-writer" "$out/bin/paper-writer"
fi
bin="$out/bin/screen-diff"
app_bin="$out/bin/paper-writer"
[ -x "$bin" ] || { echo "screens: screen-diff binary missing" >&2; exit 2; }
[ -x "$app_bin" ] || { echo "screens: paper-writer binary missing" >&2; exit 2; }

results="$out/tmp/results.jsonl"
: > "$results"

# Cooked components (typst-engine + fonts, ~40 MB) are shared across screens:
# the per-screen demo world is fresh, but installing 40 MB for each of ~64
# screens would be slow and would race the first compile. Warm them once with a
# short-lived app run, then symlink `<fresh demo>/data/components` to this dir.
components="${TW_SCREEN_COMPONENTS:-$out/components}"
if [ ! -f "$components/installed.toml" ] || ! grep -q "typst-engine" "$components/installed.toml"; then
  echo "screens: warming demo components (typst-engine, fonts)…"
  rm -rf "$components"
  warm="$(mktemp -d)"
  # 03A opens a project, which is what installs the compiler; 00A never compiles.
  TW_DEMO_DIR="$warm" "$app_bin" --demo --screen 03A > "$out/logs/components.log" 2>&1 &
  warm_pid=$!
  for _ in $(seq 1 120); do
    if [ -f "$warm/data/components/installed.toml" ] \
        && grep -q "typst-engine" "$warm/data/components/installed.toml" \
        && grep -q "fonts-thesis" "$warm/data/components/installed.toml"; then break; fi
    sleep 1
  done
  kill "$warm_pid" 2>/dev/null || true
  wait "$warm_pid" 2>/dev/null || true
  if [ -f "$warm/data/components/installed.toml" ]; then
    mkdir -p "$(dirname "$components")"
    cp -R "$warm/data/components" "$components"
  else
    echo "screens: component warmup failed (see logs/components.log); screens with a preview will differ" >&2
  fi
  rm -rf "$warm"
fi

paper_ok=1
reference_for() { # code window dst
  local code="$1" window="$2" dst="$3"
  if [ -s "$dst" ] && [ "$refresh_paper" = 0 ]; then return 0; fi
  if [ "$no_paper" = 1 ] || [ -s "$dst" ]; then return 0; fi
  local tmp
  tmp="$(mktemp -d)"
  local stdout
  if stdout="$(PAPER_OUT="$tmp" python3 "$paper_py" get_screenshot \
      "{\"fileId\":\"$paper_file\",\"nodeId\":\"$window\",\"scale\":1}" 2>&1)"; then
    local img
    img="$(printf '%s\n' "$stdout" | sed -n 's/^IMAGE: //p' | head -n 1)"
    if [ -n "$img" ] && [ -s "$img" ]; then
      cp "$img" "$dst"
      rm -rf "$tmp"
      return 0
    fi
    echo "screens: $code: Paper returned no image" >&2
  else
    printf '%s\n' "$stdout" | tail -n 3 >&2
    echo "screens: $code: Paper export failed" >&2
  fi
  rm -rf "$tmp"
  paper_ok=0
  return 1
}

fail=0
for code in "${run_codes[@]}"; do
  screen="$(screen_code "$code")"
  title="$(awk -F'\t' -v c="$code" '$1 == c { print $2 }' "$artboards")"
  window="$(awk -F'\t' -v c="$code" '$1 == c { print $4 }' "$artboards")"
  [ -n "$window" ] || { echo "screens: $code not in artboards.tsv" >&2; fail=1; continue; }
  echo "screens: $code — $title"

  actual="$out/actual/$code.png"
  reference="$out/paper/$code.png"
  heatmap="$out/diff/$code.png"
  rm -f "$actual"

  if [ "$a11y" = 1 ]; then
    export TW_A11Y_OUT="$out/a11y/$code.json"
    rm -f "$TW_A11Y_OUT"
  else
    unset TW_A11Y_OUT || true
  fi

  demo="$out/tmp/$code/demo"
  rm -rf "$out/tmp/$code"
  mkdir -p "$demo/data"
  if [ -d "$components/packages" ]; then
    ln -s "$components" "$demo/data/components"
  fi
  # shellcheck disable=SC2086
  if ! TW_DEMO_DIR="$demo" timeout 180 "$app_bin" --screen "$screen" \
      --snapshot "$actual" $(screen_args "$code") < /dev/null > "$out/logs/$code.log" 2>&1; then
    echo "screens: $code: snapshot run failed (see logs/$code.log)" >&2
  fi

  row_error=""
  if [ ! -s "$actual" ]; then row_error="no snapshot (see logs/$code.log)"; fi
  if ! reference_for "$code" "$window" "$reference"; then
    row_error="${row_error:+$row_error; }no Paper reference (cached or live)"
  fi

  diff_json=""
  if [ -z "$row_error" ]; then
    set +e
    diff_json="$("$bin" --actual "$actual" --reference "$reference" --code "$code" \
      --exceptions "$exceptions" --out "$heatmap" 2> "$out/logs/$code.diff.log")"
    status=$?
    set -e
    if [ "$status" = 2 ]; then
      row_error="screen-diff failed (see logs/$code.diff.log)"
      diff_json=""
    elif [ "$status" = 1 ]; then
      fail=1
    fi
  fi

  A11Y_COUNTS=""
  if [ -s "$out/a11y/$code.json" ]; then
    A11Y_COUNTS="$(python3 - "$out/a11y/$code.json" <<'PY'
import json, sys
r = json.load(open(sys.argv[1]))
c = r.get("counts", {})
def count(nodes):
    return sum(1 + count(n.get("children", [])) for n in nodes)
print(json.dumps({"axe": r.get("axe"), **c, "ax_nodes": count(r.get("ax", []))}))
PY
)"
  fi

  python3 - "$results" "$code" "$screen" "$title" "$row_error" "$diff_json" "$A11Y_COUNTS" <<'PY'
import json, sys
path, code, screen, title, error, diff_json, a11y = sys.argv[1:8]
row = {"code": code, "screen": screen, "title": title}
if diff_json:
    row.update(json.loads(diff_json))
if a11y:
    row["a11y"] = json.loads(a11y)
if error:
    row["error"] = error
    row.setdefault("pass", False)
with open(path, "a") as f:
    f.write(json.dumps(row) + "\n")
PY
done

"$root/scripts/screens/aggregate.py" --dir "$out" --pending "$pending" > /dev/null

passed=$(python3 -c "import json,sys; r=json.load(open(sys.argv[1])); print(r['summary']['pass'])" "$out/report.json")
total=$(python3 -c "import json,sys; r=json.load(open(sys.argv[1])); print(r['summary']['screens'])" "$out/report.json")
echo "screens: $passed/$total pass · report: $out/report.html"
if [ "$paper_ok" = 0 ]; then
  echo "screens: Paper export failed for some screens; used cached references where available." >&2
fi
exit "$fail"
