#!/usr/bin/env bash
# The base a PR's run is judged on (da_c7q5vn7r): <ref>'s newest first-parent
# commit that a green ci.yml run tested, so a red staging fails no PR behind it
# (vividn, 2026-12-10: «So staging reds still hold up everything after that»).
# The evidence is a RUN, as for main's inherited verdict (ci.yml): a `success`
# run of ci.yml triggered by a push or a dispatch on exactly that sha. A pull
# request's run is of a merged tree, never of the commit, and a cancelled or
# running one is no answer.
#
# Prints the sha. Where no commit of the last <depth> (default 50) has one, or
# the API cannot be read, prints <ref>'s tip with a warning: the run's verdict
# then is the tip's, as before this script.
#
# Usage: scripts/green-base.sh <ref> [depth], with TOKEN, SERVER and REPO in
# the env.
set -uo pipefail
ref=$1 depth=${2:-50}
tip=$(git rev-parse "$ref") || exit 1
for sha in $(git rev-list --first-parent -n "$depth" "$ref"); do
  url="${SERVER%/}/api/v1/repos/$REPO/actions/runs?head_sha=$sha&limit=50"
  runs=$(printf 'header = "Authorization: token %s"\n' "$TOKEN" | curl -sSf -K - "$url" 2>&1) ||
    { echo "::warning::could not read $url ($runs); judging on $ref's tip $tip" >&2; echo "$tip"; exit 0; }
  node -e 'let r; try { r = JSON.parse(require("fs").readFileSync(0)).workflow_runs } catch {}
    if (!Array.isArray(r)) process.exit(2)
    process.exit(r.some(r => r.workflow_id === "ci.yml" && ["push", "workflow_dispatch"].includes(r.trigger_event) && r.status === "success" && r.commit_sha === process.argv[1]) ? 0 : 1)' "$sha" <<<"$runs"
  case $? in
    1) continue ;;
    0) [ "$sha" = "$tip" ] || echo "$ref's tip $tip is not green: judging on $sha, its newest green commit" >&2
       echo "$sha"; exit 0 ;;
    *) echo "::warning::$url did not answer a run list; judging on $ref's tip $tip" >&2; echo "$tip"; exit 0 ;;
  esac
done
echo "::warning::none of $ref's last $depth commits has a green ci.yml run; judging on its tip $tip" >&2
echo "$tip"
