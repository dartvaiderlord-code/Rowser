#!/usr/bin/env bash
# Exit 0 for local PASS plus live PASS or explicit external BLOCKED only.
set -euo pipefail
report="$1"
status="$2"
if [ "$status" -ne 0 ] || grep -q '^ROWSER_DEVICE_FAIL:' "$report" || ! grep -Fxq 'ROWSER_LOCAL_PASS' "$report"; then
  echo "Google/device: FAILED"
  exit 1
fi
if grep -Fxq 'ROWSER_DEVICE_PASS' "$report" && ! grep -q '^ROWSER_GOOGLE_BLOCKED:' "$report"; then
  echo "Google: PASS (real result navigation)"
elif grep -Eq '^ROWSER_GOOGLE_BLOCKED: Google (unusual traffic challenge|consent interaction required)$' "$report" && ! grep -Fxq 'ROWSER_DEVICE_PASS' "$report"; then
  echo "Google: BLOCKED (not passed); local browser tests: PASS"
else
  echo "Google/device: FAILED (missing or inconsistent result)"
  exit 1
fi
