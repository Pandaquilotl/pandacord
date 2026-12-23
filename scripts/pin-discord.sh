#!/bin/sh
# Moves the pins of the update site's discord.json to the newest stable Discord
# the released Pandacord finds every locator on.
#
#   sh scripts/pin-discord.sh <discord.json> <release>
#
# <release> is a checkout of the commit the released loader was built from.
# Its locators are the ones people run, so a build only main supports stays
# out of the list until the fix is released. Each pin that moves becomes the
# new one's `previous`, and a build that misses a locator leaves its pin alone.
# windows-aarch64, macos-x86_64 and linux-aarch64 are not looked at, since
# locators miss there. Needs what check-discord.sh does, and cargo.
set -eu

list=${1:?usage: $0 <discord.json> <release>}
release=${2:?usage: $0 <discord.json> <release>}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for platform in windows-x86_64 linux-x86_64 macos-aarch64; do
   sh "$here/newest-discord.sh" stable "$platform" >"$work/newest.json"
   newest=$(jq -r .version "$work/newest.json")
   pinned=$(jq -re --arg p "$platform" '.distros[$p].version' "$list")
   if [ "$(printf '%s\n' "$newest" "$pinned" | sort -V | tail -n 1)" = "$pinned" ]; then
      echo "$platform: $pinned is listed, stable is $newest"
      continue
   fi
   (cd "$release" && cargo build --locked --profile dev-fast -p sigscan)
   jq --arg p "$platform" '{distros: {($p): .}}' "$work/newest.json" >"$work/pins.json"
   if ! DISCORD_PINS="$work/pins.json" sh "$here/check-discord.sh" "$platform" \
      "$release/target/dev-fast/sigscan" "$work/distro"; then
      echo "::warning::$platform: $newest is not listed, since the released Pandacord fails its check"
      continue
   fi
   rm -rf "$work/distro"
   jq --arg p "$platform" --slurpfile newest "$work/newest.json" '
      .distros[$p] |= $newest[0] + {previous: del(.previous)}
      | .desktop[$p | split("-")[0]] = $newest[0].version
   ' "$list" >"$work/list.json"
   cat "$work/list.json" >"$list"
   echo "$platform: moved from $pinned to $newest"
done
