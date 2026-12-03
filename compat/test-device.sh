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
# The fixture is a real HTTP server reachable only through the emulator's reverse port.
python3 -m http.server 8765 --bind 127.0.0.1 --directory fixtures > device-report/fixture-server.log 2>&1 &
SERVER_PID=$!
trap 'adb reverse --remove tcp:8765 >/dev/null 2>&1 || true; kill "$SERVER_PID" 2>/dev/null || true' EXIT
for i in $(seq 1 30); do
  if curl --fail --silent http://127.0.0.1:8765/index.html >/dev/null; then break; fi
  sleep 0.2
done
curl --fail --silent http://127.0.0.1:8765/index.html >/dev/null
adb reverse tcp:8765 tcp:8765
adb logcat -c
set +e
timeout 240 adb shell am instrument -w org.rowser.compat.test/.GoogleProbe | tee device-report/result.txt
STATUS=$PIPESTATUS
adb logcat -d > device-report/logcat.txt
adb shell dumpsys meminfo org.rowser.compat > device-report/meminfo.txt || true
adb shell dumpsys meminfo > device-report/system-meminfo.txt || true
adb shell screencap -p /sdcard/rowser.png && adb pull /sdcard/rowser.png device-report/screenshot.png
set -e
# Instrumentation stdout may be buffered; the terminal sentinel is authoritative.
# Local correctness and actual live result failures are mandatory failures.
if grep -q '^ROWSER_LOCAL_PASS && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt; then
  test "$STATUS" -eq 0
  echo "Google: PASS (real result navigation)" | tee device-report/google-status.txt
elif grep -q '^ROWSER_LOCAL_PASS && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt && [ "$STATUS" -eq 0 ]; then
  # The exception can occur only after localAcceptance() returned successfully.
  echo "::warning title=Google acceptance blocked::Google requested a challenge or consent. Live compatibility is NOT verified."
  echo "Google: BLOCKED (not passed); local browser tests: PASS" | tee device-report/google-status.txt
else
  echo "Google/device: FAILED" | tee device-report/google-status.txt
  exit 1
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
fi
 device-report/result.txt && grep -q '^ROWSER_DEVICE_PASS && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt; then
  test "$STATUS" -eq 0
  echo "Google: PASS (real result navigation)" | tee device-report/google-status.txt
elif grep -q '^ROWSER_GOOGLE_BLOCKED: Google ' device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt && [ "$STATUS" -eq 0 ]; then
  # The exception can occur only after localAcceptance() returned successfully.
  echo "::warning title=Google acceptance blocked::Google requested a challenge or consent. Live compatibility is NOT verified."
  echo "Google: BLOCKED (not passed); local browser tests: PASS" | tee device-report/google-status.txt
else
  echo "Google/device: FAILED" | tee device-report/google-status.txt
  exit 1
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
fi
 device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt; then
  test "$STATUS" -eq 0
  echo "Google: PASS (real result navigation)" | tee device-report/google-status.txt
elif grep -q '^ROWSER_GOOGLE_BLOCKED: Google ' device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt && [ "$STATUS" -eq 0 ]; then
  # The exception can occur only after localAcceptance() returned successfully.
  echo "::warning title=Google acceptance blocked::Google requested a challenge or consent. Live compatibility is NOT verified."
  echo "Google: BLOCKED (not passed); local browser tests: PASS" | tee device-report/google-status.txt
else
  echo "Google/device: FAILED" | tee device-report/google-status.txt
  exit 1
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
fi
 device-report/result.txt && grep -q '^ROWSER_GOOGLE_BLOCKED: Google ' device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt && [ "$STATUS" -eq 0 ]; then
  # The exception can occur only after localAcceptance() returned successfully.
  echo "::warning title=Google acceptance blocked::Google requested a challenge or consent. Live compatibility is NOT verified."
  echo "Google: BLOCKED (not passed); local browser tests: PASS" | tee device-report/google-status.txt
else
  echo "Google/device: FAILED" | tee device-report/google-status.txt
  exit 1
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
fi
 device-report/result.txt && grep -q '^ROWSER_DEVICE_PASS && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt; then
  test "$STATUS" -eq 0
  echo "Google: PASS (real result navigation)" | tee device-report/google-status.txt
elif grep -q '^ROWSER_GOOGLE_BLOCKED: Google ' device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt && [ "$STATUS" -eq 0 ]; then
  # The exception can occur only after localAcceptance() returned successfully.
  echo "::warning title=Google acceptance blocked::Google requested a challenge or consent. Live compatibility is NOT verified."
  echo "Google: BLOCKED (not passed); local browser tests: PASS" | tee device-report/google-status.txt
else
  echo "Google/device: FAILED" | tee device-report/google-status.txt
  exit 1
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
fi
 device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt; then
  test "$STATUS" -eq 0
  echo "Google: PASS (real result navigation)" | tee device-report/google-status.txt
elif grep -q '^ROWSER_GOOGLE_BLOCKED: Google ' device-report/result.txt && ! grep -q '^ROWSER_DEVICE_FAIL' device-report/result.txt && [ "$STATUS" -eq 0 ]; then
  # The exception can occur only after localAcceptance() returned successfully.
  echo "::warning title=Google acceptance blocked::Google requested a challenge or consent. Live compatibility is NOT verified."
  echo "Google: BLOCKED (not passed); local browser tests: PASS" | tee device-report/google-status.txt
else
  echo "Google/device: FAILED" | tee device-report/google-status.txt
  exit 1
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
fi
