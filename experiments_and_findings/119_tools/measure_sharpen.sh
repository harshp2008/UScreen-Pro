#!/bin/bash
# Record 119: measure the tablet sharpen pass per mode. Each mode: relaunch the app with the
# debug prop set, wait 15 s to settle, then collect 40 s of tablet and host logs.
: "${ANDROID_SERIAL:?set ANDROID_SERIAL to the tablet serial}"
OUT=/home/harsh/.local/share/uscreen-research/117/sharpen_runs
mkdir -p "$OUT"
for mode in ${MODES:-off bilinear sgsr}; do
  adb shell setprop debug.uscreen.sharpen "$mode"
  adb shell am force-stop com.uscreen
  sleep 1
  adb shell monkey -p com.uscreen -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
  sleep 15
  adb logcat -c
  start=$(date '+%Y-%m-%d %H:%M:%S')
  sleep 40
  adb logcat -d | grep -E "UScreenSharpen|UScreenDecoder" > "$OUT/$mode.tablet.log"
  journalctl --user -u uscreen --since "$start" --no-pager | grep -E "encode→display|decode\+render|TRUE E2E" > "$OUT/$mode.host.log"
  echo "$mode done $start"
done
adb shell setprop debug.uscreen.sharpen "\"\""
echo ALLDONE
