#!/usr/bin/env bash
# Start a workflow on main by workflow_dispatch and wait for it, failing if it fails.
# Used by ship-release.yml. Usage: .github/run-and-wait.sh <workflow file> [-f key=value ...]
# Needs GH_TOKEN with actions:write and GITHUB_REPOSITORY.
set -euo pipefail
wf="$1"; shift
since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
gh workflow run "$wf" -R "$GITHUB_REPOSITORY" --ref main "$@"
id=""
for _ in $(seq 1 30); do
  sleep 10
  id=$(gh run list -R "$GITHUB_REPOSITORY" --workflow "$wf" --event workflow_dispatch --branch main -L 10 \
         --json databaseId,createdAt --jq "[.[] | select(.createdAt >= \"$since\")] | sort_by(.createdAt) | .[0].databaseId // empty")
  [ -n "$id" ] && break
done
[ -n "$id" ] || { echo "::error::$wf did not start"; exit 1; }
url="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$id"
echo "$wf run: $url"
echo "- $wf: [run $id]($url)" >> "$GITHUB_STEP_SUMMARY"
gh run watch "$id" -R "$GITHUB_REPOSITORY" --interval 60 --exit-status > /dev/null
