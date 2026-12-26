#!/usr/bin/env bash
# Starts the Mac's app on a clean machine: mac-trial.sh <the .app.tar.gz> <depth of the trials, see scope.py>
# Only for GitHub's machines: it writes into the folder where the vault is.
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "only on GitHub's machines: it would overwrite the vault"; exit 1; }
fail() { echo "::error title=$1::$2"; exit 1; }
package=$1 depth=$2
D="$RUNNER_TEMP/trial"; mkdir -p "$D"
tar -xzf "$package" -C "$D"
APP="$D/Perecix Safe.app"
for f in george-safe george-safe-bridge; do
  lipo -archs "$APP/Contents/MacOS/$f" | grep arm64 | grep x86_64 || fail "Trial start" "$f was not built for both processor types"
  codesign -dv --arch arm64 "$APP/Contents/MacOS/$f" || fail "Trial start" "the arm64 part of $f is not signed, it would not start on Apple silicon"
done
"$APP/Contents/MacOS/george-safe" &
PID=$!
sleep 15
kill -0 $PID 2>/dev/null || fail "Trial start" "the app has quit"
echo "::notice title=Trial start (macOS)::Perecix Safe has started and is running"
python3 .github/scripts/tab-trial.py "$D" || fail Tab "it can't be dragged as it should"
kill $PID || true
[ "$depth" != texts ] || exit 0

# The updater puts the new content in the place of the bundle with the old name (George Safe.app), then starts it again
# with the open command.
curl -sfL -o "$D/old.tar.gz" https://github.com/gyorgyreti/perecix-safe/releases/download/v0.6.7/George.Safe_aarch64.app.tar.gz
tar -xzf "$D/old.tar.gz" -C "$D"
APP="$D/George Safe.app"
[ -d "$APP" ] || fail Upgrade "0.6.7 is not there"
DATA="$HOME/Library/Application Support/George Safe"; mkdir -p "$DATA"
cp crates/vault-core/tests-data/george-safe-0.6.7.json "$DATA/vault.gsafe"
rm -rf "$APP"; mkdir "$APP"
tar -xzf "$package" -C "$APP" --strip-components 1
open -n -g "$APP"; sleep 12
pgrep -f "$APP/Contents/MacOS/george-safe" || fail Upgrade "the new app does not start from the bundle with the old name"
cmp crates/vault-core/tests-data/george-safe-0.6.7.json "$DATA/vault.gsafe" || fail Upgrade "the vault file has changed"
[ "$(plutil -extract CFBundleDisplayName raw "$APP/Contents/Info.plist")" = "Perecix Safe" ] || fail Upgrade "not the new name"
[ "$(plutil -extract CFBundleIdentifier raw "$APP/Contents/Info.plist")" = "hu.gyorgyreti.georgesafe" ] || fail Upgrade "the identifier has changed"
echo "::notice title=Upgrade (macOS)::the new app starts from the bundle with the old name too, the vault stayed in its place"
pkill -f "$APP/Contents/MacOS/george-safe" || true
