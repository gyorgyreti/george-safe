#!/usr/bin/env bash
# Makes the Mac's installer, one for both kinds of Mac, and the package installed copies update from. On GitHub's machine
# (build.yml) and on our own computer (build-here.sh) alike. Needs GOOGLE_CLIENT_JSON; app/node_modules has to be there.
set -euo pipefail
fail() { echo "::error title=Mac installer::$1"; exit 1; }
jq -e '.installed.client_id // .web.client_id' <<< "${GOOGLE_CLIENT_JSON:-}" > /dev/null || fail "GOOGLE_CLIENT_JSON is missing or not an OAuth client file"
both=target/universal-apple-darwin/release
(cd app && TAURI_ENV_TARGET_TRIPLE=universal-apple-darwin npm run bridge:release && npm run build)
# "tauri build" makes the two kinds one after the other. Side by side they take little longer than one: the last step of
# each uses a single processor core.
MACOSX_DEPLOYMENT_TARGET=$(jq -r .bundle.macOS.minimumSystemVersion app/src-tauri/tauri.conf.json); export MACOSX_DEPLOYMENT_TARGET
cargo build --release -p george-safe --bins --features tauri/custom-protocol --target aarch64-apple-darwin --target x86_64-apple-darwin
mkdir -p $both
lipo -create -output $both/george-safe target/{aarch64,x86_64}-apple-darwin/release/george-safe
for kind in arm64 x86_64; do
  [ "$(otool -arch $kind -l $both/george-safe | awk '$1 == "minos" || ($1 == "version" && v) {print $2; exit} /LC_VERSION_MIN_MACOSX/ {v=1}')" = "$MACOSX_DEPLOYMENT_TARGET" ] ||
    fail "the $kind part does not start on macOS $MACOSX_DEPLOYMENT_TARGET"
done
# Now and then macOS does not let go of the disk image ("Resource busy"): only the packing is tried again. Only our own
# image is let go, the computer may have others open.
packed=
for i in 1 2 3; do
  if (cd app && npx tauri bundle --target universal-apple-darwin --bundles app,dmg); then packed=yes; break; fi
  hdiutil info | awk -v ours="$PWD/$both/" '/^image-path/ {o = index($0, ours)} o && /^\/dev\/disk[0-9]+[ \t]/ {print $1}' | xargs -n1 hdiutil detach -force || true
  rm -f $both/bundle/macos/rw.*.dmg; sleep 10
done
[ -n "$packed" ] || fail "it could not be packed"
COPYFILE_DISABLE=1 tar -czf "target/Perecix Safe_universal.app.tar.gz" -C $both/bundle/macos "Perecix Safe.app"
