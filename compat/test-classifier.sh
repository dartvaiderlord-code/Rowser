#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
check(){
  local expected="$1" status="$2" payload="$3" actual=0
  printf '%s\n' "$payload" > "$tmp"
  bash classify-device.sh "$tmp" "$status" >/dev/null || actual=$?
  test "$actual" -eq "$expected"
}
check 0 0 $'ROWSER_LOCAL_PASS\nROWSER_DEVICE_PASS'
check 0 0 $'ROWSER_LOCAL_PASS\nROWSER_GOOGLE_BLOCKED: Google unusual traffic challenge'
check 0 0 $'ROWSER_LOCAL_PASS\nROWSER_GOOGLE_BLOCKED: Google consent interaction required'
check 1 0 'ROWSER_DEVICE_PASS'
check 1 0 'ROWSER_GOOGLE_BLOCKED: Google unusual traffic challenge'
check 1 0 $'ROWSER_LOCAL_PASS\nROWSER_DEVICE_FAIL: back failed'
check 1 0 $'ROWSER_LOCAL_PASS\nROWSER_DEVICE_PASS\nROWSER_GOOGLE_BLOCKED: Google unusual traffic challenge'
check 1 124 $'ROWSER_LOCAL_PASS\nROWSER_DEVICE_PASS'
check 1 0 'ROWSER_LOCAL_PASS'
check 1 0 $'ROWSER_LOCAL_PASS\nROWSER_GOOGLE_BLOCKED: Google unknown error'
echo "Device status classifier: 10/10 passed"
