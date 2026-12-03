#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
SDK="$ANDROID_HOME"; BT="$SDK/build-tools/35.0.0"; JAR="$SDK/platforms/android-34/android.jar"
mkdir -p device-report build/probe/classes build/probe/dex
adb shell dumpsys webviewupdate > device-report/webview.txt
adb install -r dist/rowser-x86_64.apk
javac --release 8 -cp "$JAR" -d build/probe/classes android/GoogleProbe.java
"$BT/d8" --min-api 26 --lib "$JAR" --output build/probe/dex $(find build/probe/classes -name '*.class')
"$BT/aapt2" link -I "$JAR" --manifest android/TestManifest.xml -o build/probe/unsigned.apk
(cd build/probe/dex; zip -q -0 ../unsigned.apk classes.dex)
"$BT/zipalign" -f 4 build/probe/unsigned.apk build/probe/aligned.apk
"$BT/apksigner" sign --ks build/debug.keystore --ks-pass pass:android --key-pass pass:android --out build/probe/test.apk build/probe/aligned.apk
adb install -r build/probe/test.apk
adb logcat -c
set +e
timeout 240 adb shell am instrument -w org.rowser.compat.test/.GoogleProbe | tee device-report/result.txt
STATUS=$PIPESTATUS
adb logcat -d > device-report/logcat.txt
adb shell dumpsys meminfo org.rowser.compat > device-report/meminfo.txt || true
adb shell dumpsys meminfo > device-report/system-meminfo.txt || true
adb shell screencap -p /sdcard/rowser.png && adb pull /sdcard/rowser.png device-report/screenshot.png
set -e
test "$STATUS" -eq 0
grep -q ROWSER_DEVICE_PASS device-report/result.txt
