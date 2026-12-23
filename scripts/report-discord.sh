#!/bin/sh
# Keeps one open issue listing the Discord builds whose locators miss, from
# the check workflow's `needs` context on stdin.
#
#   printf '%s' "$NEEDS" | sh scripts/report-discord.sh
#
# Each output a job lists is `clean` when all of its builds passed, a Markdown
# line for each build that missed, or empty when it stopped for another reason,
# like a download that failed. The issue only closes when all of them are
# clean. Needs jq, and gh with GH_TOKEN and GH_REPO set.
set -eu

label='discord build'
title='New Discord builds break Pandacord'

outputs=$(jq -c '[.[].outputs[]]')
breaks=$(printf '%s' "$outputs" | jq -r '.[] | select(. != "" and . != "clean")')
# Android and each of the desktop channels.
all=4
clean=$(printf '%s' "$outputs" | jq '[.[] | select(. == "clean")] | length')
open=$(gh issue list --label "$label" --state open --json number --jq '.[0].number // empty')

if [ -n "$breaks" ]; then
   # shellcheck disable=SC2016 # Markdown's backticks
   body=$(printf 'Pandacord on `main` cannot find these in the newest Discord builds:\n\n%s\n\nThe check workflow keeps this list current and closes the issue when every build passes.' "$breaks")
   if [ -z "$open" ]; then
      gh label create "$label" --color D93F0B --description 'A new Discord build moved something Pandacord hooks' --force
      gh issue create --title "$title" --label "$label" --assignee xBandaku --body "$body"
   elif [ "$(gh issue view "$open" --json body --jq .body)" != "$body" ]; then
      gh issue edit "$open" --body "$body"
   fi
elif [ -n "$open" ] && [ "$clean" -eq "$all" ]; then
   gh issue close "$open" --comment 'Every locator is found on the newest builds again.'
fi
