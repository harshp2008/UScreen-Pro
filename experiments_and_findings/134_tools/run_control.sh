#!/usr/bin/env bash
# Record 134: run the decoder probe on one stream on the tablet and fetch dumped frames.
# Usage: run_control.sh STREAM.bin OUT_DIR [extra "-e key value" probe arguments...]
# Frames dumped by the probe (-e dump FROM-TO) are pulled into OUT_DIR and removed from the tablet.
set -euo pipefail
bin=${1:?stream}; out=${2:?out dir}; shift 2
files=/sdcard/Android/data/com.uscreen.decoderprobe/files
name=$(basename "$bin")
mkdir -p "$out"
adb push "$bin" "$files/" >/dev/null
timeout 300 adb shell am instrument -w -e file "$name" "$@" com.uscreen.decoderprobe/.Probe | grep 'result=' | tee "$out/result.txt"
for f in $(adb shell ls "$files" | tr -d '\r' | grep '^dump_'); do
  adb pull "$files/$f" "$out/" >/dev/null
  adb shell rm "$files/$f"
  ffmpeg -v error -y -i "$out/$f" -vf scale=368:230 "$out/${f%.pgm}.png"
done
adb shell rm "$files/$name"
