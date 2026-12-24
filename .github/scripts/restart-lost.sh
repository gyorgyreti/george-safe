#!/usr/bin/env bash
# GitHub may find no free machine for a job, and ends it after a quarter of an hour without a single step. If a finished run
# has failed only for this, those jobs are started again, three times at most: restart-lost.sh <run>
# It fails if something else went wrong too.
set -euo pipefail
[ "$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$1" --jq .run_attempt)" -le 3 ]
[ "$(gh run view "$1" --json jobs --jq '[.jobs[] | select(.conclusion == "failure" or .conclusion == "cancelled") | (.steps // [] | length) == 0] | length > 0 and all')" = true ]
gh run rerun "$1" --failed
echo "::notice title=Started again::GitHub had no free machine: https://github.com/$GITHUB_REPOSITORY/actions/runs/$1"
sleep 30
