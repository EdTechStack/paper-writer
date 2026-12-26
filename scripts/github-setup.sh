#!/usr/bin/env bash
# Configure the public GitHub repository (Issue 7 §3.3): description, homepage,
# topics, merge settings, labels, rulesets, security features, Pages and the
# `release` environment. Idempotent: run it again after a settings change.
#
#   scripts/github-setup.sh            # dry run: print every gh call
#   scripts/github-setup.sh --apply    # run it (needs `gh auth login` as the owner)
#
# Repo settings that have no API (Discussions categories and pinned posts,
# social preview image) are listed in docs/plan/07-launch-checklist.md.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# Must equal REPO in crates/core/src/product.rs (the product constants are the
# contract; this shell script cannot read Rust at run time).
REPO="EdTechStack/paper-writer"
OWNER_LOGIN="Enderjado"
SITE_URL="https://edtechstack.github.io/paper-writer/"
DESCRIPTION="A calm, native macOS app for writing a thesis or paper in Typst or LaTeX."
TOPICS="thesis,typst,latex,academic-writing,tauri,rust,reference-manager,students"

dry_run=1
for arg in "$@"; do
  case "$arg" in
    --apply) dry_run=0 ;;
    --dry-run) dry_run=1 ;;
    -h|--help)
      sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "error: unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

print_cmd() {
  printf '  gh'
  for arg in "$@"; do
    case "$arg" in
      *[[:space:]]*) printf " '%s'" "$arg" ;;
      *) printf ' %s' "$arg" ;;
    esac
  done
  printf '\n'
}

run() {
  if [ "$dry_run" -eq 1 ]; then
    print_cmd "$@"
  else
    gh "$@"
  fi
}

# Failures here are reported but do not stop the rest of the setup.
best_effort() {
  if [ "$dry_run" -eq 1 ]; then
    print_cmd "$@"
  elif ! gh "$@" >/dev/null 2>&1; then
    echo "warning: optional step failed: gh $*" >&2
  fi
}

if [ "$dry_run" -eq 0 ]; then
  command -v gh >/dev/null || { echo "error: gh is not installed" >&2; exit 1; }
  gh auth status >/dev/null 2>&1 || { echo "error: run 'gh auth login' as the owner first" >&2; exit 1; }
fi

echo "Repository: $REPO"
if [ "$dry_run" -eq 1 ]; then
  echo "Mode: dry run (use --apply to change anything)"
else
  echo "Mode: apply"
fi
echo

echo "1. Description, homepage, merge settings, wiki off, Discussions on"
run api -X PATCH "repos/$REPO" \
  -f "description=$DESCRIPTION" \
  -f "homepage=$SITE_URL" \
  -F has_wiki=false \
  -F has_discussions=true \
  -F allow_merge_commit=false \
  -F allow_squash_merge=true \
  -F allow_rebase_merge=true \
  -F allow_update_branch=true \
  -F allow_auto_merge=true \
  -F delete_branch_on_merge=true
echo

echo "2. Topics"
run repo edit "$REPO" --add-topic "$TOPICS"
echo

echo "3. Labels (existing labels are updated)"
labels=(
  "bug|d73a4a|Something does not work"
  "enhancement|a2eeef|New feature or improvement"
  "docs|0075ca|Documentation only"
  "good first issue|7057ff|Small, well-scoped, good for a first contribution"
  "help wanted|008672|The maintainers would welcome help"
  "needs-triage|fbca04|Not reviewed yet"
  "platform: macOS|1d76db|Only on macOS"
  "platform: Windows|1d76db|Only on Windows"
  "platform: Linux|1d76db|Only on Linux"
  "engine: Typst|5319e7|Typst engine or preview"
  "engine: LaTeX|5319e7|LaTeX engine or preview"
  "area: research|0e8a16|Library, reader, notes, citations"
  "area: writing|0e8a16|Editor, preview, export"
  "area: history|0e8a16|Version history and milestones"
  "area: export|0e8a16|PDF, DOCX and LaTeX export"
  "template|c5def5|University templates"
  "wontfix|ffffff|Will not be worked on"
  "duplicate|cfd3d7|Already reported"
  "ci: full|b60205|Run the expensive release build on this PR"
  "perf|e99695|Performance"
)
for entry in "${labels[@]}"; do
  IFS='|' read -r name color description <<<"$entry"
  run label create "$name" --repo "$REPO" --color "$color" --description "$description" --force
done
echo

echo "4. Rulesets (files under .github/rulesets)"
ruleset_id() {
  gh api --paginate "repos/$REPO/rulesets" --jq ".[] | select(.name == \"$1\") | .id" 2>/dev/null | head -n 1
}
for file in .github/rulesets/*.json; do
  name="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["name"])' "$file")"
  if [ "$dry_run" -eq 1 ]; then
    echo "  # create '$name' from $file, or update it with PUT repos/$REPO/rulesets/<id>"
    run api -X POST "repos/$REPO/rulesets" --input "$file"
  else
    id="$(ruleset_id "$name" || true)"
    if [ -n "$id" ]; then
      gh api -X PUT "repos/$REPO/rulesets/$id" --input "$file" >/dev/null
      echo "  updated ruleset '$name' (id $id)"
    else
      gh api -X POST "repos/$REPO/rulesets" --input "$file" >/dev/null
      echo "  created ruleset '$name'"
    fi
  fi
done
echo

echo "5. Security features"
run api -X PATCH "repos/$REPO" \
  -F "security_and_analysis[secret_scanning][status]=enabled" \
  -F "security_and_analysis[secret_scanning_push_protection][status]=enabled"
run api -X PUT "repos/$REPO/vulnerability-alerts"
run api -X PUT "repos/$REPO/automated-security-fixes"
run api -X PUT "repos/$REPO/private-vulnerability-reporting"
# Default setup picks the eligible languages (JS/TS and Rust). Rust support is
# still rolling out; a failure here is not fatal, the checklist verifies it.
best_effort api -X PATCH "repos/$REPO/code-scanning/default-setup" \
  -f state=configured -f query_suite=default
echo

echo "6. GitHub Pages (GitHub Actions build, workflow in .github/workflows/pages.yml)"
if [ "$dry_run" -eq 1 ]; then
  echo "  # if Pages is not enabled yet:"
  run api -X POST "repos/$REPO/pages" -f build_type=workflow
  echo "  # if it exists:"
  run api -X PUT "repos/$REPO/pages" -f build_type=workflow
else
  if gh api "repos/$REPO/pages" >/dev/null 2>&1; then
    gh api -X PUT "repos/$REPO/pages" -f build_type=workflow >/dev/null
    echo "  updated Pages (build type: workflow)"
  else
    gh api -X POST "repos/$REPO/pages" -f build_type=workflow >/dev/null
    echo "  enabled Pages (build type: workflow)"
  fi
fi
echo

echo "7. Environment 'release' (owner approval before any release secret is used)"
if [ "$dry_run" -eq 1 ]; then
  echo "  # reviewer: $OWNER_LOGIN (id looked up with gh api users/$OWNER_LOGIN)"
  echo "  gh api -X PUT repos/$REPO/environments/release --input <reviewer json>"
else
  owner_id="$(gh api "users/$OWNER_LOGIN" --jq .id)"
  body="$(mktemp)"
  trap 'rm -f "$body"' EXIT
  printf '{"wait_timer":0,"prevent_self_review":false,"reviewers":[{"type":"User","id":%s}],"deployment_branch_policy":null}' \
    "$owner_id" >"$body"
  gh api -X PUT "repos/$REPO/environments/release" --input "$body" >/dev/null
  echo "  release environment requires approval from $OWNER_LOGIN"
fi
echo

cat <<'MANUAL'
Manual steps that GitHub has no API for (also in docs/plan/07-launch-checklist.md):
  - Discussions categories: 📣 Announcements (maintainers only), 🙏 Q&A (answerable),
    💡 Ideas, 🎓 University templates, 🙌 Show and tell, 💬 General.
  - Pin the welcome post and the "How to report a bug" post.
  - Upload the 1280×640 social preview image.
  - Approve the first workflow run of each external contributor.
MANUAL
