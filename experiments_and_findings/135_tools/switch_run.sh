#!/bin/bash
# Record 135: one test-switch run on the tablet.
# Usage: switch_run.sh <label> <mode> <seconds with the switch on> <seconds after clearing it>
# Restarts the UScreen app (force-stop, then start with the ports, as the daemon does; the app keeps
# its token), samples, about every 3 s, whether the slower-picture note is on screen, then copies the
# run's decoder events. Output: ~/uscreen-decoder-logs/r135/runs/<label>.txt (local: device log).
set -u
D=R52X708AEHK
PKG=com.harshp2008.uscreenpro
L=$1; MODE=$2; ON=$3; AFTER=$4
OUT=~/uscreen-decoder-logs/r135/runs
mkdir -p "$OUT"
F="$OUT/$L.txt"
rm -f "$F"

note() {
  adb -s $D shell 'uiautomator dump /sdcard/r135_ui.xml >/dev/null 2>&1; grep -c "Slower picture" /sdcard/r135_ui.xml; rm -f /sdcard/r135_ui.xml' 2>/dev/null | tr -d '\r'
}

T0=$(adb -s $D shell date '+%m-%d\ %H:%M:%S' | tr -d '\r')
adb -s $D shell setprop debug.uscreen.fake_hw "$MODE"
adb -s $D shell am force-stop $PKG
adb -s $D shell am start -n $PKG/com.uscreen.MainActivity --ei video_port 8890 --ei input_port 8891 >/dev/null
echo "run $L mode=$MODE on=${ON}s after=${AFTER}s start $T0" >> "$F"
# By elapsed time, not by count: one uiautomator sample takes about 3 s.
SECONDS=0
while [ "$SECONDS" -lt "$ON" ]; do echo "$(date +%H:%M:%S) switch on, note $(note)" >> "$F"; done
adb -s $D shell setprop debug.uscreen.fake_hw '""'
echo "$(date +%H:%M:%S) switch cleared" >> "$F"
SECONDS=0
while [ "$SECONDS" -lt "$AFTER" ]; do echo "$(date +%H:%M:%S) note $(note)" >> "$F"; done
echo "--- decoder events" >> "$F"
adb -s $D shell "awk -v t='$T0' '\$1\" \"\$2 >= t' /sdcard/Android/data/$PKG/files/diag/decoder.log" | grep -vE ' (stats|sharpen) ' >> "$F"
echo "wrote $F"
