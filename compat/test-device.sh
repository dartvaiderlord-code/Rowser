#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
SDK="$ANDROID_HOME"; BT="$SDK/build-tools/35.0.0"; JAR="$SDK/platforms/android-34/android.jar"
mkdir -p device-report build/probe/classes build/probe/dex
# Bound every adb operation, including diagnostics and cleanup.
device(){ timeout --kill-after=5s 20s adb "$@"; }
device shell dumpsys webviewupdate > device-report/webview.txt
device install --no-incremental -r dist/rowser-x86_64.apk
javac --release 8 -cp "$JAR" -d build/probe/classes android/GoogleProbe.java
"$BT/d8" --min-api 26 --lib "$JAR" --output build/probe/dex $(find build/probe/classes -name '*.class')
"$BT/aapt2" link -I "$JAR" --manifest android/TestManifest.xml -o build/probe/unsigned.apk
(cd build/probe/dex; zip -q -0 ../unsigned.apk classes.dex)
"$BT/zipalign" -f 4 build/probe/unsigned.apk build/probe/aligned.apk
"$BT/apksigner" sign --ks build/debug.keystore --ks-pass pass:android --key-pass pass:android --out build/probe/test.apk build/probe/aligned.apk
device install --no-incremental -r build/probe/test.apk
python3 - <<'PY'
import struct,zlib,pathlib,random
def chunk(kind,data):
    return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data)&0xffffffff)
header=struct.pack('>IIBBBBB',2,2,8,2,0,0,0)
pixels=b'\0\x20\x80\xe0\xee\x70\x40'*2
pathlib.Path('fixtures/test-image.png').write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',header)+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b''))
rng=random.Random(40)
size=256
header=struct.pack('>IIBBBBB',size,size,8,2,0,0,0)
pixels=b''.join(b'\0'+bytes(rng.randrange(256) for _ in range(size*3)) for _ in range(size))
pathlib.Path('fixtures/speed-image.png').write_bytes(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',header)+chunk(b'IDAT',zlib.compress(pixels))+chunk(b'IEND',b''))
PY
python3 fixture-server.py </dev/null >device-report/fixture-server.log 2>&1 &
SERVER_PID=$!
cleanup(){
  kill "$SERVER_PID" 2>/dev/null || true
  wait "$SERVER_PID" 2>/dev/null || true
  timeout --kill-after=2s 5s adb reverse --remove tcp:8765 >/dev/null 2>&1 || true
}
trap cleanup EXIT
for i in $(seq 1 30); do
  if curl --max-time 1 --fail --silent http://127.0.0.1:8765/index.html >/dev/null; then break; fi
  sleep 0.2
done
curl --max-time 2 --fail --silent http://127.0.0.1:8765/index.html >/dev/null
device reverse tcp:8765 tcp:8765
device shell rm -f /data/local/tmp/rowser-probe.png /data/local/tmp/rowser-probe-mem.txt
device logcat -c
# No pipe to tee: bound the entire instrumentation command; print the report afterwards.
STATUS=0
timeout --kill-after=5s 420s adb shell am instrument -w org.rowser.compat.test/.GoogleProbe >device-report/result.txt 2>&1 || STATUS=$?
cat device-report/result.txt
printf 'Instrumentation exit status: %s\n' "$STATUS"
device shell am force-stop org.rowser.compat.test >/dev/null 2>&1 || true
# Best-effort diagnostics, but never override the actual acceptance result.
device logcat -d >device-report/logcat.txt || true
device pull /data/local/tmp/rowser-probe-mem.txt device-report/meminfo.txt || true
device pull /data/local/tmp/rowser-probe.png device-report/screenshot.png || true
RESULT=0
bash classify-device.sh device-report/result.txt "$STATUS" >device-report/google-status.txt || RESULT=$?
cat device-report/google-status.txt
if grep -q '^Google: BLOCKED' device-report/google-status.txt; then
  echo "::warning title=Google acceptance blocked::Live Google compatibility is NOT verified."
fi
if [ -n "$GITHUB_STEP_SUMMARY" ]; then
  cat device-report/google-status.txt >> "$GITHUB_STEP_SUMMARY"
  grep -E '^ROWSER_(PERF|ENERGY|STARTUP_PASS|CACHE_PASS|SMART_MEMORY_PASS|SAME_ORIGIN_PASS|SCROLL_PASS|SITE_CACHE_PASS|COMFORT_PASS|COMFORT_TWO_PASS|COMPACT_LIMIT_PASS|WIDGETS_PASS|NATIVE_TURBO_PASS|NATIVE_TURBO_UNSUPPORTED|ADBLOCK2_PASS|RELEASE_DEFAULTS_PASS) ' device-report/result.txt >> "$GITHUB_STEP_SUMMARY" || true
fi
exit "$RESULT"
