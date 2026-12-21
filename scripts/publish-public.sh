#!/usr/bin/env bash
# Publish the current tree to the public repository as one clean root commit
# (Issue 7 R2: fresh history, old history stays in the private archive).
#
#   scripts/publish-public.sh                      # dry run: print the plan
#   scripts/publish-public.sh --apply              # create + push the root commit
#   scripts/publish-public.sh --apply --remote git@github.com:EdTechStack/paper-writer.git
#
# The commit contains exactly the tree of HEAD. Ignored and untracked files are
# not published. The script never force-pushes: it refuses when the remote
# already has branches.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

# Must equal REPO in crates/core/src/product.rs (the product constants are the
# contract; this shell script cannot read Rust at run time).
REPO="EdTechStack/paper-writer"
REMOTE="https://github.com/$REPO.git"
BRANCH="main"
MESSAGE="Paper Writer 0.9.0"
dry_run=1

while [ $# -gt 0 ]; do
  case "$1" in
    --apply) dry_run=0 ;;
    --dry-run) dry_run=1 ;;
    --remote)
      [ $# -ge 2 ] || { echo "error: --remote needs a URL" >&2; exit 2; }
      REMOTE="$2"
      shift
      ;;
    --branch)
      [ $# -ge 2 ] || { echo "error: --branch needs a name" >&2; exit 2; }
      BRANCH="$2"
      shift
      ;;
    --message)
      [ $# -ge 2 ] || { echo "error: --message needs text" >&2; exit 2; }
      MESSAGE="$2"
      shift
      ;;
    -h|--help)
      sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "error: unknown argument: $1" >&2
      exit 2
      ;;
  esac
  shift
done

if [ -n "$(git status --porcelain)" ]; then
  echo "error: the working tree is not clean; commit or stash first" >&2
  exit 1
fi

tree="$(git rev-parse HEAD^{tree})"
files="$(git ls-tree -r --name-only HEAD | wc -l | tr -d ' ')"
size="$(git ls-tree -r -l HEAD | awk '{s += $4} END {printf "%.1f", s / 1048576}')"

echo "Source:  $root (HEAD $(git rev-parse --short HEAD))"
echo "Remote:  $REMOTE"
echo "Branch:  $BRANCH"
echo "Commit:  one root commit, $files files, ${size} MiB, no parent"
echo "Author:  Paper Writer <noreply@paper-writer.invalid>"
echo

if [ "$dry_run" -eq 1 ]; then
  echo "Dry run. Would run:"
  echo "  tree=$tree"
  echo "  commit=\$(GIT_AUTHOR_NAME='Paper Writer' GIT_AUTHOR_EMAIL='noreply@paper-writer.invalid' \\"
  echo "    GIT_COMMITTER_NAME='Paper Writer' GIT_COMMITTER_EMAIL='noreply@paper-writer.invalid' \\"
  echo "    git commit-tree $tree -m '$MESSAGE')"
  echo "  git push $REMOTE \"\$commit:refs/heads/$BRANCH\""
  echo
  echo "Use --apply to publish. Nothing was changed."
  exit 0
fi

if [ -n "$(git ls-remote --heads "$REMOTE" 2>/dev/null || true)" ]; then
  echo "error: $REMOTE already has branches; refusing to rewrite its history" >&2
  echo "       (the public repo must start empty; delete it and create it again)" >&2
  exit 1
fi

commit="$(
  GIT_AUTHOR_NAME='Paper Writer' \
  GIT_AUTHOR_EMAIL='noreply@paper-writer.invalid' \
  GIT_COMMITTER_NAME='Paper Writer' \
  GIT_COMMITTER_EMAIL='noreply@paper-writer.invalid' \
  git commit-tree "$tree" -m "$MESSAGE"
)"
git push "$REMOTE" "$commit:refs/heads/$BRANCH"
echo
echo "Published $(git rev-parse --short "$commit") to $REMOTE ($BRANCH)."
echo "Next: scripts/github-setup.sh --apply"
