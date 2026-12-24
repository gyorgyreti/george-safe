#!/usr/bin/env bash
# Makes the Windows installer and the APK of the current commit on this PC, tries the APK in emulators, and hands both over to
# the Build workflow, which makes the Mac's installer, tries the Windows one on a clean machine and signs the APK. The
# Windows pair of build-here.sh; what is said there holds here too: no signing key, and it runs only when started.
#
#   & "$env:ProgramFiles\Git\bin\bash.exe" .github/scripts/build-here-windows.sh     from PowerShell; its own "bash" may be WSL's
#
#   (nothing)   commit first, start this, then push and open the pull request (or start Build by hand)
#   --no-hand   the same without GitHub, to look at the files
#   --all       every trial, whatever changed
#
# The draft release is named local-windows-<key> here, so that Build knows which files come. The installer is only made
# here: trying it would stop the Safe installed on this PC, and write into the folder where its vault is.
# Never run it on someone else's pull request: it runs what is in it.
#
# Everything it needs is in ~/.perecix-build (PERECIX_BUILD to change it): rustup, cargo, jdk, sdk, google_client.json, and
# jq and gh in bin. See "Building on our own PC" in the README.
set -euo pipefail
case $(uname) in MINGW* | MSYS* | CYGWIN*) ;; *) echo "Start it with Git's bash on Windows; build-here.sh is for the Mac."; exit 1 ;; esac
hand=yes depth=
for a in "$@"; do case $a in --no-hand) hand= ;; --all) depth=full ;; *) echo "unknown: $a"; exit 2 ;; esac; done
repo=$(git rev-parse --show-toplevel); cd "$repo"
name=perecix-safe
export GH_REPO=gyorgyreti/$name
T=$(cygpath -m "${PERECIX_BUILD:-$HOME/.perecix-build}"); W=$T/$name; mkdir -p "$W" "$T/avd"
began=$SECONDS
say() { printf '%4d s  %s\n' $((SECONDS - began)) "$*"; }
[ -z "$(git status --porcelain)" ] || { echo "Commit first: the files have to come from a commit."; exit 1; }
for f in rustup cargo/bin/cargo.exe jdk/bin/java.exe sdk/ndk sdk/emulator bin/jq.exe google_client.json; do
  [ -e "$T/$f" ] || { echo "$T/$f is missing, see the README."; exit 1; }
done

# The tools keep their own things in the same folder, not in the user's.
export RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo npm_config_cache=$T/npm GRADLE_USER_HOME=$T/gradle CI=true PYTHONUTF8=1 \
  JAVA_HOME=$T/jdk ANDROID_HOME=$T/sdk ANDROID_USER_HOME=$T/android ANDROID_AVD_HOME=$T/avd ANDROID_ADB_SERVER_PORT=5137
NDK_HOME=$(ls -d "$T"/sdk/ndk/* | sort -V | tail -1); export NDK_HOME
PATH=$(cygpath -u "$T")/bin:$(cygpath -u "$T")/cargo/bin:$(cygpath -u "$T")/jdk/bin:$PATH
GOOGLE_CLIENT_JSON=$(cat "$T/google_client.json"); export GOOGLE_CLIENT_JSON
adb=$ANDROID_HOME/platform-tools/adb.exe
jq() { command jq.exe "$@" | tr -d '\r'; }

commit=$(git rev-parse HEAD); key=$(.github/scripts/tested.sh key); draft=local-windows-$key
version=$(jq -r .version app/src-tauri/tauri.conf.json)
if [ -n "$hand" ]; then
  gh auth status > /dev/null 2>&1 || { echo "gh is not signed in: gh auth login"; exit 1; }
  if gh release view "local-$key" > /dev/null 2>&1; then echo "Our Mac is already working on this."; exit 1; fi
  gh release view "$draft" > /dev/null 2>&1 || gh release create "$draft" --draft --title "Being built on our own PC" --notes "Build takes the files from here, then deletes it." > /dev/null
  say "GitHub knows about it: push now"
fi
pids=()
# Windows programs don't end with the bash that started them: the whole tree has to be ended by Windows.
stop() { local w; w=$(cat "/proc/$1/winpid" 2> /dev/null) && MSYS_NO_PATHCONV=1 taskkill /F /T /PID "$w" > /dev/null 2>&1 || true; }
finish() {
  code=$?
  for p in ${pids[@]+"${pids[@]}"}; do stop "$p"; done
  if [ "$(cat "$T/running/pid" 2> /dev/null)" = $$ ]; then
    "$adb" kill-server 2> /dev/null || true
    # What is left of our own emulators, the hung ones too: only programs that run from our folder.
    powershell -NoProfile -Command "Get-Process | Where-Object { \$_.Path -like '$(cygpath -w "$T")\sdk\emulator\*' } | Stop-Process -Force" > /dev/null 2>&1 || true
    rm -rf "$T/running"
  fi
  if [ $code != 0 ] && [ -n "$hand" ]; then
    gh release delete "$draft" --yes 2> /dev/null || true
    say "it failed: run all the jobs of Build again, and GitHub makes everything itself"
  fi
}
trap finish EXIT
# One at a time on this computer, of all our apps: emulators that have to share it are too slow for the trials. (A folder, as
# Git's bash makes copies instead of links.)
told=
until mkdir "$T/running" 2> /dev/null; do
  other=$(cat "$T/running/pid" 2> /dev/null || true)
  if [ -n "$other" ] && ! kill -0 "$other" 2> /dev/null; then rm -rf "$T/running"; continue; fi
  [ -n "$told" ] || say "waiting for another build here"; told=yes; sleep 5
done
echo $$ > "$T/running/pid"

# Two copies, as two builds in one folder would wait for each other. What was compiled earlier stays in them.
copy() {
  [ -d "$W/$1/.git" ] || git clone -q --no-checkout -c core.autocrlf=false -c core.longpaths=true "$repo" "$W/$1"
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

windows() {
  copy windows
  # The NSIS that Tauri downloads stays in the copy too, not in the user's folder.
  .github/scripts/windows-installer.sh --config '{"bundle":{"useLocalToolsDir":true}}'
}
# The emulator is x86, phones are ARM, but this Android image can run ARM code too: the very APK that goes out is tried.
android() {
  copy android
  mkdir -p "$GRADLE_USER_HOME/init.d"; cp .github/scripts/maven-mirror.init.gradle "$GRADLE_USER_HOME/init.d/"
  # Gradle's helpers would stay for hours with gigabytes of memory, which the emulators need.
  echo org.gradle.daemon.idletimeout=20000 > "$GRADLE_USER_HOME/gradle.properties"
  .github/scripts/android-apk.sh "$W/out/unsigned.apk" aarch64 armv7
  ANDROID_KEYSTORE='' .github/scripts/sign-apk.sh "$W/out/unsigned.apk" "$W/trial"
}
upload() {
  cd "$W/out"; gh release upload "$draft" --clobber ./*-setup.exe unsigned.apk
}
emulator() {
  local port=$1; shift
  "$ANDROID_HOME/emulator/emulator.exe" -avd phone -port "$port" -no-window -no-audio -no-boot-anim -dns-server 8.8.8.8,1.1.1.1 \
    -gpu host -memory 3072 -cores 3 "$@"
}
# What is meant for the phone, with its own paths: Git's bash would make Windows paths of them.
phone_sh() { local port=$1; shift; MSYS2_ARG_CONV_EXCL='*' "$adb" -s "emulator-$port" shell "$@" | tr -d '\r'; }
booted() {  # booted <port> <process id> <half seconds>
  for _ in $(seq "$3"); do
    [ "$(phone_sh "$1" getprop sys.boot_completed 2> /dev/null)" != 1 ] || return 0
    kill -0 "$2" 2> /dev/null || return 1
    sleep 0.5
  done
  return 1
}
# As in build-here.sh: a phone started once, saved when it is calm; every trial starts from that state.
phone() {
  local emu calm
  # Not with avdmanager.bat: it would cut the image's name at the semicolons.
  echo no | java "-Dcom.android.sdkmanager.toolsdir=$ANDROID_HOME/cmdline-tools/latest" -cp "$ANDROID_HOME/cmdline-tools/latest/lib/avdmanager-classpath.jar" \
    com.android.sdklib.tool.AvdManagerCli create avd --force -n phone -k "system-images;android-35;google_apis;x86_64" -d pixel_6
  emulator 5600 -wipe-data -no-snapshot-load -no-snapshot-save & emu=$!
  booted 5600 $emu 600
  "$adb" -s emulator-5600 root; "$adb" -s emulator-5600 wait-for-device
  for _ in $(seq 60); do
    sleep 4
    calm=$(phone_sh 5600 cat /proc/pressure/cpu | sed -n 's/^some .*avg60=\([0-9]*\).*/\1/p')
    echo "busy: $calm %"
    [ "${calm:-100}" -ge 10 ] || break
  done
  "$adb" -s emulator-5600 emu avd snapshot save ready
  "$adb" -s emulator-5600 emu kill; wait $emu || true
  [ -e "$ANDROID_AVD_HOME/phone.avd/snapshots/ready/snapshot.pb" ]
}
trial() {
  local part=$1 port=$2 emu try up=
  # Now and then one of the emulators started together hangs before Android would start: then it is started again.
  for try in 1 2 3; do
    emulator "$port" -read-only -snapshot ready -no-snapshot-save > "$W/emulator-$part.log" 2>&1 & emu=$!
    if booted "$port" $emu 60; then up=yes; break; fi
    echo "The phone has not started ($try)."; stop $emu
  done
  [ -n "$up" ] || { tail -20 "$W/emulator-$part.log" | cut -c1-200; return 1; }
  # The saved phone connects again, see build-here.sh.
  for try in 1 2 3 4; do
    phone_sh "$port" "cmd connectivity airplane-mode enable; sleep 2; cmd connectivity airplane-mode disable
      for i in 1 2 3 4 5 6 7 8 9 10 11 12; do ping -c 1 -W 1 accounts.google.com 2>&1 | grep -q '^PING ' && exit 0; sleep 1; done; exit 1" && break
    echo "The phone is not online yet ($try)."
  done
  ANDROID_SERIAL=emulator-$port GOOGLE_CLIENT=true python "$W/android/.github/scripts/android-trial.py" "$W/trial/perecix-safe-$version.apk" "$W/screenshots/$part" "$part"
  "$adb" -s "emulator-$port" emu kill
}

mkdir -p "$W/out" "$W/trial"; find "$W/out" "$W/trial" "$W/windows/target/release/bundle" "$W/windows/target/release/nsis" -type f -delete 2> /dev/null || true
if [ ! -e "$ANDROID_AVD_HOME/phone.avd/snapshots/ready/snapshot.pb" ]; then
  say "a new phone for the trials, only this once"; step phone phone; all_well
fi
step windows windows
step android android
all_well
cp "$W"/windows/target/release/bundle/nsis/*-setup.exe "$W/out/"
[ -z "$hand" ] || step upload upload  # it goes while the trials run
# The emulators get the computer for themselves: next to a compiler they lose touches, and the trials fail for nothing.
parts=$(cd "$W/android" && python .github/scripts/scope.py $depth 2> /dev/null | tr -d '\r' | sed -n 's/^android=//p')
port=5600
for part in $(jq -r '.[]' <<< "$parts"); do step "trial-$part" trial "$part" $port; port=$((port + 2)); sleep 2; done
all_well

jq -n --arg commit "$commit" --argjson android "$parts" '{commit: $commit, android: $android}' > "$W/out/ready.json"
say "made and tried: $(cd "$W/out" && ls | tr '\n' ' ')"
if [ -n "$hand" ]; then
  # Build takes the files when it sees this one
  gh release upload "$draft" --clobber "$W/out/ready.json"
  say "handed over to Build"
fi
