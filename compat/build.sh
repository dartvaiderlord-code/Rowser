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
mkdir -p "$OUT/classes" "$OUT/dex" "$OUT/lib/$ABI" "$PWD/dist"
mkdir -p "$OUT/generated"
"$BT/aapt2" compile --dir android/res -o "$OUT/resources.zip"
# Generate R.java before javac; widgets use actual linked resource IDs.
"$BT/aapt2" link -I "$JAR" --manifest android/AndroidManifest.xml --auto-add-overlay -R "$OUT/resources.zip" --java "$OUT/generated" -o "$OUT/unsigned.apk"
javac --release 8 -cp "$JAR" -d "$OUT/classes" android/MainActivity.java android/ImageClipboardProvider.java android/ImageFiles.java android/AdBlock.java android/ScrollMemory.java android/RustyWidgets.java "$OUT/generated/org/rowser/compat/R.java"
"$BT/d8" --min-api 26 --lib "$JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class')
cp "target/$TRIPLE/release/librowser_core.so" "$OUT/lib/$ABI/"
(cd "$OUT/dex"; zip -q -0 ../unsigned.apk classes.dex)
(cd "$OUT"; zip -q -0 unsigned.apk "lib/$ABI/librowser_core.so")
KEY="$PWD/build/debug.keystore"
if [ ! -f "$KEY" ]; then
  keytool -genkeypair -keystore "$KEY" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Rowser CI,O=Development,C=US"
fi
"$BT/zipalign" -P 16 -f 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"
"$BT/apksigner" sign --ks "$KEY" --ks-pass pass:android --key-pass pass:android --out "dist/rowser-$ABI.apk" "$OUT/aligned.apk"
"$BT/apksigner" verify --verbose "dist/rowser-$ABI.apk"
unzip -l "dist/rowser-$ABI.apk" | grep "lib/$ABI/librowser_core.so"
