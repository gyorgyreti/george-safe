#!/usr/bin/env bash
# Makes the unsigned APK for the processors given, all in one package: android-apk.sh <where to put it> <aarch64|armv7|x86_64>...
# On GitHub's machine (build.yml) and on our own computer (build-here.sh) alike. Needs ANDROID_HOME, NDK_HOME, JAVA_HOME and
# GOOGLE_CLIENT_JSON; app/node_modules has to be there.
set -euo pipefail
out=$1; shift
android=app/src-tauri/gen/android/app
(cd app && npx tauri android init --ci)
cp -r app/src-tauri/icons/android/* $android/src/main/res/
rm -f $android/src/main/res/drawable*/ic_launcher_*.xml
# The app's window stays when the phone's font size, theme or network changes too. Android would make a new one otherwise, and
# Tauri does not follow it: the page would slide under the clock and Back would leave the app.
perl -pi -e 's/(android:configChanges=")/$1mcc|mnc|touchscreen|navigation|fontScale|density|layoutDirection|colorMode|fontWeightAdjustment|grammaticalGender|assetsPaths|/' $android/src/main/AndroidManifest.xml
grep -q 'configChanges="mcc.*|uiMode' $android/src/main/AndroidManifest.xml

# Tauri compiles for one processor after the other. When it asks for the first one, this cargo makes them all side by side;
# the later calls find theirs ready. The C compilers are named for each, as Tauri names only that of the one it asks for.
clang=$(ls -d "$NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
cmd=; [ ! -e "$clang/llvm-ar.exe" ] || cmd=.cmd  # on Windows
targets=() args=()
for kind in "$@"; do
  case $kind in
    aarch64) t=aarch64-linux-android cc=$t ;;
    armv7) t=armv7-linux-androideabi cc=armv7a-linux-androideabi ;;
    x86_64) t=x86_64-linux-android cc=$t ;;
  esac
  args+=(--target "$kind") targets+=("$t")
  export "CC_${t//-/_}=$clang/${cc}24-clang$cmd" "CXX_${t//-/_}=$clang/${cc}24-clang++$cmd" "AR_${t//-/_}=$clang/llvm-ar${cmd:+.exe}"
done
together=$(mktemp -d); real=$(command -v cargo)
cat > "$together/script" <<EOF
#!/usr/bin/env bash
if [ "\$1" = build ] && [ ! -e "$together/done" ]; then
  touch "$together/done"
  more=()
  for t in ${targets[*]}; do [[ " \$* " == *" --target \$t "* ]] || more+=(--target "\$t"); done
  # From empty, two of Tauri's plugins may write the same file at the same time and fail: then one after the other after all.
  if [ \${#more[@]} != 0 ]; then "$real" "\$@" "\${more[@]}" && exit 0; fi
fi
exec "$real" "\$@"
EOF
chmod +x "$together/script"
if [ -z "$cmd" ]; then mv "$together/script" "$together/cargo"; else
  # Windows starts only a real program by the name of cargo: this one starts the script.
  cat > "$together/cargo.rs" <<EOF
fn main() {
    let done = std::process::Command::new(r"$(cygpath -w "$(command -v bash)")").arg(r"$(cygpath -w "$together/script")")
        .args(std::env::args_os().skip(1)).env("MSYS2_ARG_CONV_EXCL", "*").status().unwrap();
    std::process::exit(done.code().unwrap_or(1));
}
EOF
  rustc -o "$(cygpath -w "$together/cargo.exe")" "$(cygpath -w "$together/cargo.rs")"
fi
apk() { (cd app && PATH="$together:$PATH" npx tauri android build --apk "${args[@]}" --ci); }
# Gradle now and then finds a library twice when it goes on from an earlier build: then it starts from the beginning.
apk || { [ -d $android/build ] && find $android/build -delete && apk; }
made=($android/build/outputs/apk/*/release/*-unsigned.apk)
[ ${#made[@]} = 1 ] && [ -f "${made[0]}" ] || { echo "::error title=APK::there has to be one unsigned APK: ${made[*]}"; exit 1; }
mkdir -p "$(dirname "$out")"; cp "${made[0]}" "$out"
