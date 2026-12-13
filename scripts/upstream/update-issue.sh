#!/usr/bin/env bash
set -euo pipefail

title="$1"
report="$2"
closing_comment="$3"

number=$(TITLE="$title" gh issue list --state open --search "in:title \"$title\"" --json number,title \
  --jq '.[] | select(.title == env.TITLE) | .number' | head -n 1)
if [[ -s "$report" ]]; then
  if [[ -n "$number" ]]; then
    gh issue edit "$number" --body-file "$report"
  else
    gh issue create --title "$title" --body-file "$report"
  fi
elif [[ -n "$number" ]]; then
  gh issue close "$number" --comment "$closing_comment"
fi
