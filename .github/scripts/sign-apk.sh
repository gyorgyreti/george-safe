#!/usr/bin/env bash
# Signs an APK: sign-apk.sh <unsigned APK> <folder to put it in>. With the ANDROID_KEYSTORE secret if it is set, so it
# installs over the old version on the phone; without it, with a new throwaway key, only good for trying out: release.yml
# does not let that out.
set -euo pipefail
apk=$1 out=$2
bt=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
signer=$bt/apksigner; [ -e "$signer" ] || signer=$signer.bat  # on Windows
work=$(mktemp -d); trap 'rm -f "$work"/ks.jks "$work"/aligned.apk' EXIT
if [ -n "${ANDROID_KEYSTORE:-}" ]; then
  echo "$ANDROID_KEYSTORE" | base64 -d > "$work/ks.jks"
  pass=$ANDROID_KEYSTORE_PASSWORD
else
  echo "::warning title=Signing::no ANDROID_KEYSTORE - signed with a throwaway key, the old version has to be removed before an update"
  pass=throwaway-key
  keytool -genkeypair -keystore "$work/ks.jks" -storepass "$pass" -keypass "$pass" -alias george-safe \
    -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Perecix Safe"
fi
version=$(jq -r .version app/src-tauri/tauri.conf.json | tr -d '\r')
mkdir -p "$out"
# The signing key keeps its old name (alias): this is its name in the keystore.
"$bt/zipalign" -f -p 4 "$apk" "$work/aligned.apk"
"$signer" sign --ks "$work/ks.jks" --ks-pass "pass:$pass" --ks-key-alias george-safe --out "$out/perecix-safe-$version.apk" "$work/aligned.apk"
"$signer" verify "$out/perecix-safe-$version.apk"
# The 0.6.x on phones looks for the update under this old name.
cp "$out/perecix-safe-$version.apk" "$out/george-safe-$version.apk"
