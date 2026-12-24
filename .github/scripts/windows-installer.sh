#!/usr/bin/env bash
# Makes the Windows installer: windows-installer.sh [<more for "tauri build">...]. On GitHub's machine (build.yml) and on our
# own PC (build-here-windows.sh) alike, in Git's bash. Needs GOOGLE_CLIENT_JSON; app/node_modules has to be there.
set -euo pipefail
fail() { echo "::error title=$1::$2"; exit 1; }
jq -e '.installed.client_id // .web.client_id' <<< "${GOOGLE_CLIENT_JSON:-}" > /dev/null || fail "Windows installer" "GOOGLE_CLIENT_JSON is missing or not an OAuth client file"
(cd app && npx tauri build --bundles nsis "$@")

# The Hungarian texts of the installer and the uninstaller.
texts=$(find target/release/nsis -name '*.ns[hi]' -exec grep -h LANG_HUNGARIAN {} +) || fail Translation "there is no Hungarian language file in the installer"
for k in createDesktop deleteAppData appRunningOkKill appRunning; do
  grep -qE "LangString $k \\$\{LANG_HUNGARIAN\} \".+\"" <<< "$texts" || fail Translation "the Hungarian text is missing: $k"
done
if grep -qF '{{product_name}}' <<< "$texts"; then fail Translation "unprocessed template mark in the Hungarian text"; fi
echo "::notice title=Translation::the Hungarian texts of the installer and the uninstaller are there"
