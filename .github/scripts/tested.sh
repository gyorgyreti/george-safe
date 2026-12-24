#!/usr/bin/env bash
# Which Build has already made and tried this very content?
#   tested.sh key          the content's key: every file but the documents (*.md) and what only a release or build-here*.sh uses, as
#                          neither changes what is made and tried
#   tested.sh find <key>   the id of the Build run that tried it, or nothing
# Build leaves an artifact named tested-<key> once all its jobs have passed. Only runs of our own branches count: a pull
# request from a fork can leave an artifact with any name.
set -euo pipefail
case "$1" in
  key) git ls-tree -r HEAD | grep -vE '\.md$|\.github/(workflows/release\.yml|scripts/(latest\.mjs|assemble\.sh|publish\.sh|restart-lost\.sh|build-here(-windows)?\.sh|check-release\.py))$' | sha256sum | cut -c1-40 ;;
  find)
    gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=tested-$2" --jq '.artifacts[]
      | select(.expired | not) | .workflow_run | select(.repository_id == .head_repository_id) | .id' |
      while read -r run; do
        if [ "$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$run" --jq .path)" = .github/workflows/build.yml ]; then echo "$run"; break; fi
      done ;;
esac
