#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
SDK="$ANDROID_HOME"
NDK="$ANDROID_NDK_HOME"
BT="$SDK/build-tools/35.0.0"
JAR="$SDK/platforms/android-34/android.jar"
TOOL="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
ABI="$1"
case "$ABI" in
  arm64-v8a) TRIPLE=aarch64-linux-android; LINKER="$TOOL/aarch64-linux-android26-clang";;
  x86_64) TRIPLE=x86_64-linux-android; LINKER="$TOOL/x86_64-linux-android26-clang";;
  *) exit 2;;
esac
export CARGO_TARGET_DIR="$PWD/target"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
cargo --config "target.$TRIPLE.linker=\"$LINKER\"" build --release --target "$TRIPLE" --lib
OUT="$PWD/build/$ABI"
mkdir -p "$OUT/lib/$ABI" "$PWD/dist"
cp "target/$TRIPLE/release/librowser_core.so" "$OUT/lib/$ABI/"
KEY="$PWD/build/debug.keystore"
if [ ! -f "$KEY" ]; then
  keytool -genkeypair -keystore "$KEY" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Rowser CI,O=Development,C=US"
fi
# Gradle resolves and packages the official AndroidX transitive dependencies.
# Retry temporary repository/network failures only. A compilation error still fails CI.
gradle_log="$OUT/gradle-build.log"
for attempt in 1 2 3; do
  if gradle --no-daemon --console=plain -p android-build -ProwserAbi="$ABI" assembleRelease 2>&1 | tee "$gradle_log"; then
    break
  fi
  if [ "$attempt" -eq 3 ] || ! grep -Eiq 'status code (429|502|503|504)|Too Many Requests|Connection (reset|timed out)|Read timed out|Temporary failure in name resolution' "$gradle_log"; then
    echo "Gradle failed; see $gradle_log" >&2
    exit 1
  fi
  delay=$((attempt * 30))
  echo "Temporary repository/network failure. Retry $((attempt + 1))/3 after ${delay}s."
  sleep "$delay"
done
cp android-build/build/outputs/apk/release/android-build-release.apk "dist/rowser-$ABI.apk"
"$BT/apksigner" verify --verbose "dist/rowser-$ABI.apk"
"$BT/zipalign" -c -P 16 4 "dist/rowser-$ABI.apk"
unzip -l "dist/rowser-$ABI.apk" | grep "lib/$ABI/librowser_core.so"
