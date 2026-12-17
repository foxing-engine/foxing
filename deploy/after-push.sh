#!/bin/bash
# after-push.sh [sha] : every workflow the pushed commit started, waited for, and
# said: CI and both deploys, not the driver's alone. Exits 1 if any is not green.
#
# Why (12-16): the site's deploy failed its check thirteen times over a day while
# only the driver's deploy was being watched. Run after every push to main.
set -u
sha=${1:-$(git rev-parse HEAD)}
for _ in $(seq 1 80); do
  runs=$(gh run list --commit "$sha" --limit 20 --json name,status,conclusion 2>/dev/null || echo '[]')
  left=$(printf '%s' "$runs" | jq '[.[] | select(.status != "completed")] | length')
  [ "$(printf '%s' "$runs" | jq length)" -gt 0 ] && [ "$left" -eq 0 ] && break
  sleep 15
done
printf '%s' "$runs" | jq -r '.[] | (if .status != "completed" then "STILL RUNNING" elif .conclusion == "success" then "green" else "RED (" + .conclusion + ")" end) + "  " + .name'
bad=$(printf '%s' "$runs" | jq '[.[] | select(.name != "Notify Discord" and (.status != "completed" or (.conclusion != "success" and .conclusion != "skipped")))] | length')
[ "$bad" -eq 0 ]
