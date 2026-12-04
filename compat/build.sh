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
gradle --no-daemon -p android-build -ProwserAbi="$ABI" assembleRelease
cp android-build/build/outputs/apk/release/android-build-release.apk "dist/rowser-$ABI.apk"
"$BT/apksigner" verify --verbose "dist/rowser-$ABI.apk"
"$BT/zipalign" -c -P 16 4 "dist/rowser-$ABI.apk"
unzip -l "dist/rowser-$ABI.apk" | grep "lib/$ABI/librowser_core.so"
