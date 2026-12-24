#!/usr/bin/env bash
# Makes and tries the Mac's installer and the APK of the current commit on this Mac, much faster than GitHub's free
# machines, and hands them over to the Build workflow, which makes the rest, tries the Mac's installer on a clean machine
# and signs the APK. No signing key is needed here, and nothing here waits for work from GitHub: it runs only when started.
#
#   build-here.sh             commit first, start this, then push and open the pull request (or start Build by hand)
#   build-here.sh --no-hand   the same without GitHub, to look at the files
#   build-here.sh --all       every trial, whatever changed
#
# It tells GitHub about itself first (a draft release named local-<key>, seen only by those who may write to the
# repository), and Build waits for it. If this computer is off, nobody starts it, and Build makes everything itself.
# Never run it on someone else's pull request: it runs what is in it.
#
# Everything it needs is in ~/.perecix-build (PERECIX_BUILD to change it): rustup, cargo, jdk, sdk and google_client.json.
# See "Building on our own Mac" in the README.
set -euo pipefail
hand=yes depth=
for a in "$@"; do case $a in --no-hand) hand= ;; --all) depth=full ;; *) echo "unknown: $a"; exit 2 ;; esac; done
repo=$(git rev-parse --show-toplevel); cd "$repo"
name=perecix-safe
export GH_REPO=gyorgyreti/$name
T=${PERECIX_BUILD:-$HOME/.perecix-build}; W=$T/$name; mkdir -p "$W" "$T/home" "$T/avd"
began=$SECONDS
say() { printf '%4d s  %s\n' $((SECONDS - began)) "$*"; }
[ -z "$(git status --porcelain)" ] || { echo "Commit first: the files have to come from a commit."; exit 1; }
for f in rustup cargo/bin/cargo jdk/bin/java sdk/ndk sdk/emulator google_client.json; do [ -e "$T/$f" ] || { echo "$T/$f is missing, see the README."; exit 1; }; done

commit=$(git rev-parse HEAD); key=$(.github/scripts/tested.sh key); draft=local-$key
version=$(jq -r .version app/src-tauri/tauri.conf.json)
if [ -n "$hand" ]; then
  if gh release view "local-windows-$key" > /dev/null 2>&1; then echo "Our PC is already working on this."; exit 1; fi
  gh release view "$draft" > /dev/null 2>&1 || gh release create "$draft" --draft --title "Being built on our own Mac" --notes "Build takes the files from here, then deletes it." > /dev/null
  say "GitHub knows about it: push now"
fi
pids=()
stop() { local c; for c in $(pgrep -P "$1"); do stop "$c"; done; kill "$1" 2> /dev/null || true; }
finish() {
  code=$?
  for p in ${pids[@]+"${pids[@]}"}; do stop "$p"; done
  for port in $(seq 5600 2 5606); do "$ANDROID_HOME/platform-tools/adb" -s "emulator-$port" emu kill > /dev/null 2>&1 || true; done
  "$ANDROID_HOME/platform-tools/adb" kill-server 2> /dev/null || true
  if [ $code != 0 ] && [ -n "$hand" ]; then
    HOME=$user gh release delete "$draft" --yes 2> /dev/null || true
    say "it failed: run all the jobs of Build again, and GitHub makes everything itself"
  fi
  [ "$(readlink "$T/running")" != $$ ] || rm -f "$T/running"
}

user=$HOME
# The tools keep their own things in the same folder, not in the user's.
export HOME=$T/home RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo npm_config_cache=$T/npm GRADLE_USER_HOME=$T/gradle CI=true \
  JAVA_HOME=$T/jdk ANDROID_HOME=$T/sdk ANDROID_USER_HOME=$T/android ANDROID_AVD_HOME=$T/avd ANDROID_ADB_SERVER_PORT=5137
NDK_HOME=$(ls -d "$T"/sdk/ndk/* | sort -V | tail -1); export NDK_HOME
for n in $(ls -d "$user"/.nvm/versions/node/v* 2> /dev/null | sort -V | tail -1); do PATH=$n/bin:$PATH; done  # the newest one
PATH=$T/cargo/bin:$T/jdk/bin:$PATH
GOOGLE_CLIENT_JSON=$(cat "$T/google_client.json"); export GOOGLE_CLIENT_JSON
adb=$ANDROID_HOME/platform-tools/adb
trap finish EXIT
# One at a time on this computer, of all our apps: emulators that have to share it are too slow for the trials.
told=
until ln -s $$ "$T/running" 2> /dev/null; do
  if ! kill -0 "$(readlink "$T/running")" 2> /dev/null; then rm -f "$T/running"; continue; fi
  [ -n "$told" ] || say "waiting for another build here"; told=yes; sleep 5
done

# Two copies, as two builds in one folder would wait for each other. What was compiled earlier stays in them.
copy() {
  [ -d "$W/$1/.git" ] || git clone -q --no-checkout "$repo" "$W/$1"
  git -C "$W/$1" fetch -q --tags --force "$repo" "$commit"
  git -C "$W/$1" checkout -q --force --detach "$commit"
  cd "$W/$1"
  if ! cmp -s app/package-lock.json app/node_modules/.made-from; then (cd app && npm ci); cp app/package-lock.json app/node_modules/.made-from; fi
}
# Runs a step in the background, its output goes to a file.
step() {
  local n=$1; shift
  (
    s=$SECONDS; set +e
    (set -e; "$@") > "$W/$n.log" 2>&1
    if [ $? = 0 ]; then say "$n: ready in $((SECONDS - s)) s"; else say "$n: FAILED, see $W/$n.log"; tail -25 "$W/$n.log"; exit 1; fi
  ) &
  pids+=($!)
}
all_well() { local p bad=; for p in "${pids[@]}"; do wait "$p" || bad=yes; done; pids=(); [ -z "$bad" ] || exit 1; }

mac() {
  copy mac
  .github/scripts/mac-installer.sh
}
# The keychain's test would ask on the screen here: it is only compiled, and runs on GitHub's Mac.
mac_tests() {
  cd "$W/mac"
  cargo test -p vault-core
  cargo test -p george-safe --lib --no-run --target x86_64-apple-darwin --message-format=json > "$W/tests.json"
  cp "$(jq -r 'select(.reason == "compiler-artifact" and .profile.test and .target.name == "george_safe_lib") | .executable' "$W/tests.json" | tail -1)" "$W/out/keychain-test"
}
android() {
  copy android
  mkdir -p "$GRADLE_USER_HOME/init.d"; cp .github/scripts/maven-mirror.init.gradle "$GRADLE_USER_HOME/init.d/"
  .github/scripts/android-apk.sh "$W/out/unsigned.apk" aarch64 armv7
  ANDROID_KEYSTORE='' .github/scripts/sign-apk.sh "$W/out/unsigned.apk" "$W/trial"
}
upload() {
  cd "$W/out"; HOME=$user gh release upload "$draft" --clobber ./*.dmg ./*.app.tar.gz unsigned.apk keychain-test
}
emulator() {
  local port=$1; shift
  "$ANDROID_HOME/emulator/emulator" -avd phone -port "$port" -no-window -no-audio -no-boot-anim -dns-server 8.8.8.8,1.1.1.1 \
    -gpu host -memory 3072 -cores 3 "$@"
}
booted() {  # booted <port> <process id>
  for _ in $(seq 200); do
    [ "$("$adb" -s "emulator-$1" shell getprop sys.boot_completed 2> /dev/null)" != 1 ] || return 0
    kill -0 "$2" 2> /dev/null || return 1
    sleep 0.5
  done
  return 1
}
# A new phone is busy with itself for a minute or two after its first start, and an app may not answer in time. So it is
# started once, and its state is saved when it is calm; every trial starts from that state, in a few seconds.
phone() {
  local emu calm
  echo no | "$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" create avd --force -n phone -k "system-images;android-35;google_apis;arm64-v8a" -d pixel_6
  emulator 5600 -wipe-data -no-snapshot-load & emu=$!
  booted 5600 $emu
  "$adb" -s emulator-5600 root; "$adb" -s emulator-5600 wait-for-device
  for _ in $(seq 60); do
    sleep 4
    calm=$("$adb" -s emulator-5600 shell cat /proc/pressure/cpu | sed -n 's/^some .*avg60=\([0-9]*\).*/\1/p')
    echo "busy: $calm %"
    [ "${calm:-100}" -ge 10 ] || break
  done
  "$adb" -s emulator-5600 emu avd snapshot save ready
  "$adb" -s emulator-5600 emu kill; wait $emu || true
  [ -e "$ANDROID_AVD_HOME/phone.avd/snapshots/ready/snapshot.pb" ]
}
trial() {
  local part=$1 port=$2 emu
  emulator "$port" -read-only -snapshot ready -no-snapshot-save > "$W/emulator-$part.log" 2>&1 & emu=$!
  booted "$port" $emu || { tail -20 "$W/emulator-$part.log"; return 1; }
  # What the saved phone knows of its network is not true any more, so it connects again. Now and then neither of its
  # networks comes up (the radio needs a moment between off and on); then once more.
  local try
  for try in 1 2 3 4; do
    "$adb" -s "emulator-$port" shell "cmd connectivity airplane-mode enable; sleep 2; cmd connectivity airplane-mode disable
      for i in 1 2 3 4 5 6 7 8 9 10 11 12; do ping -c 1 -W 1 accounts.google.com 2>&1 | grep -q '^PING ' && exit 0; sleep 1; done; exit 1" && break
    echo "The phone is not online yet ($try)."
  done
  ANDROID_SERIAL=emulator-$port GOOGLE_CLIENT=true python3 "$W/android/.github/scripts/android-trial.py" "$W/trial/perecix-safe-$version.apk" "$W/screenshots/$part" "$part"
  "$adb" -s "emulator-$port" emu kill
}

mkdir -p "$W/out"; find "$W/out" "$W/trial" "$W/mac/target/universal-apple-darwin/release/bundle" -type f -delete 2> /dev/null || true
if [ ! -e "$ANDROID_AVD_HOME/phone.avd/snapshots/ready/snapshot.pb" ]; then
  say "a new phone for the trials, only this once"; step phone phone; wait "${pids[0]}" || exit 1; pids=()
fi
step mac mac
step android android
wait "${pids[1]}" || exit 1
wait "${pids[0]}" || exit 1
step mac-tests mac_tests
wait "${pids[${#pids[@]}-1]}" || exit 1
cp "$W"/mac/target/universal-apple-darwin/release/bundle/dmg/*.dmg "$W"/mac/target/*.app.tar.gz "$W/out/"
[ -z "$hand" ] || step upload upload  # it goes while the trials run
# The emulators get the computer for themselves: next to a compiler they lose touches, and the trials fail for nothing.
parts=$(cd "$W/android" && python3 .github/scripts/scope.py $depth 2> /dev/null | sed -n 's/^android=//p')
port=5600
for part in $(jq -r '.[]' <<< "$parts"); do step "trial-$part" trial "$part" $port; port=$((port + 2)); done
all_well

jq -n --arg commit "$commit" --argjson android "$parts" '{commit: $commit, android: $android}' > "$W/out/ready.json"
say "made and tried: $(cd "$W/out" && ls | tr '\n' ' ')"
if [ -n "$hand" ]; then
  # Build takes the files when it sees this one
  HOME=$user gh release upload "$draft" --clobber "$W/out/ready.json"
  say "handed over to Build"
fi
