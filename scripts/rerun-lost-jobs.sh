#!/usr/bin/env bash
# Re-run CI jobs that GitHub dropped because no hosted runner was free ("The job was
# not acquired by Runner of type hosted"). Real failures, cancelled runs, closed PRs
# and runs replaced by a newer push are left alone. Used by rerun-lost-jobs.yml.
#
#   scripts/rerun-lost-jobs.sh            # dry run: print what would be re-run
#   scripts/rerun-lost-jobs.sh --apply
set -euo pipefail

repo="${GITHUB_REPOSITORY:-EdTechStack/paper-writer}"
max_attempts=6
apply=0
[ "${1:-}" = "--apply" ] && apply=1

since="$(python3 -c 'import datetime as d; print((d.datetime.now(d.timezone.utc) - d.timedelta(hours=24)).strftime("%Y-%m-%dT%H:%M:%SZ"))')"
open_heads="$(gh api --paginate "repos/$repo/pulls?state=open&per_page=100" --jq '.[].head.sha' | jq -Rsc 'split("\n")')"

for workflow in ci.yml release-app.yml release-components.yml; do
  # Only the newest run per branch and event: re-running an older one would replace it.
  gh api --paginate "repos/$repo/actions/workflows/$workflow/runs?per_page=100&created=>=$since" --jq '.workflow_runs[]' |
    jq -rs --argjson heads "$open_heads" --argjson max "$max_attempts" '
      group_by([.head_repository.id, .head_branch, .event])[] | max_by(.id)
      | select(.status == "completed" and (.conclusion == "failure" or .conclusion == "cancelled"))
      | select(.run_attempt < $max)
      | select(.event != "pull_request" or (.head_sha as $sha | $heads | index($sha)))
      | "\(.id) \(.run_attempt) \(.head_branch)"' |
    while read -r run attempt branch; do
      lost=0
      for job in $(gh api --paginate "repos/$repo/actions/runs/$run/jobs?per_page=100" \
        --jq '.jobs[] | select(.conclusion == "cancelled" and (.runner_id // 0) == 0) | .id'); do
        messages="$(gh api "repos/$repo/check-runs/$job/annotations" --jq '.[].message')"
        [[ "$messages" == *"not acquired by Runner"* ]] && lost=1
      done
      [ "$lost" -eq 1 ] || continue
      echo "$workflow run $run ($branch): no runner on attempt $attempt, re-running"
      if [ "$apply" -eq 1 ]; then
        gh api -X POST "repos/$repo/actions/runs/$run/rerun-failed-jobs" >/dev/null ||
          echo "::warning::could not re-run $run"
      fi
    done
done
