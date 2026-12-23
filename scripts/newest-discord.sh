#!/bin/sh
# Prints the newest desktop build on one of Discord's channels, as a `distros`
# entry of web/discord.json.
#
#   sh scripts/newest-discord.sh <channel> <platform>
#
# <channel> is stable, ptb or canary, and <platform> a `distros` key, like
# windows-x86_64. The version, URL and SHA-256 are the updater's. It gives no
# size, so that comes from the download's headers. Needs jq and curl.
set -eu

channel=${1:?usage: $0 <channel> <platform>}
platform=${2:?usage: $0 <channel> <platform>}
case $platform in
   windows-x86_64) query='platform=win&arch=x64' ;;
   linux-x86_64) query='platform=linux&arch=x64' ;;
   macos-aarch64) query='platform=osx&arch=arm64' ;;
   *)
      echo "$platform: no updater name for it" >&2
      exit 2
      ;;
esac

full=$(curl -fsS --proto =https --retry 3 \
   "https://discord.com/api/updates/distributions/phoenix/manifests/latest?channel=$channel&$query" |
   jq -ce .full)
url=$(printf '%s' "$full" | jq -re .url)
size=$(curl -fsSIL --proto =https --retry 3 "$url" | tr -d '\r' |
   awk 'tolower($1) == "content-length:" { n = $2 } END { if (n == "") exit 1; print n }')
printf '%s' "$full" | jq -e --argjson size "$size" \
   '{version: (.host_version | map(tostring) | join(".")), url, sha256: .package_sha256, size: $size}'
