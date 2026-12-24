#!/usr/bin/env bash
# What do installed copies see? The new version, and the very files that were tried: offered.sh <system>...
set -euo pipefail
at="https://github.com/$GITHUB_REPOSITORY/releases/latest/download/latest.json"
for i in $(seq 12); do
  if curl -sfL "$at" -o offered.json && cmp -s offered.json out/latest.json; then break; fi
  sleep 5
done
cmp offered.json out/latest.json || { echo "::error::$at is not that of $VERSION"; exit 1; }
for system in "$@"; do
  url=$(jq -er --arg s "$system" '.platforms[$s].url' offered.json)
  curl -sfL "$url" | cmp - "out/${url##*/}"
  echo "::notice title=Offered::$VERSION for $system"
done
