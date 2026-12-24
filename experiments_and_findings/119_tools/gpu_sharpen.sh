#!/bin/bash
# Record 119: tablet GPU load per sharpen mode (Samsung /sys/kernel/gpu, read-only).
: "${ANDROID_SERIAL:?set ANDROID_SERIAL to the tablet serial}"
OUT=/home/harsh/.local/share/uscreen-research/117/sharpen_runs/gpu.txt
: > "$OUT"
for mode in off bilinear sgsr; do
  adb shell setprop debug.uscreen.sharpen "$mode"
  adb shell am force-stop com.uscreen; sleep 1
  adb shell monkey -p com.uscreen -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
  sleep 12
  for i in $(seq 1 20); do
    echo "$mode $(adb shell 'cat /sys/kernel/gpu/gpu_busy /sys/kernel/gpu/gpu_clock' | tr -d '\r%' | tr '\n' ' ')" >> "$OUT"
    sleep 1
  done
done
adb shell setprop debug.uscreen.sharpen '""'
adb shell am force-stop com.uscreen; sleep 1
adb shell monkey -p com.uscreen -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
awk '{b[$1]+=$2; c[$1]+=$3; n[$1]++} END {for (m in n) printf "%s busy %.0f%% clock %.0f MHz (%d samples)\n", m, b[m]/n[m], c[m]/n[m]/1000, n[m]}' "$OUT"
