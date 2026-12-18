#!/bin/bash
# Record 119: put a still text window on the tablet, screenshot the tablet in each sharpen mode,
# then close the window. Only the zenity PID this script starts is stopped.
: "${ANDROID_SERIAL:?set ANDROID_SERIAL to the tablet serial}"
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
D=/home/harsh/.local/share/uscreen-research/117/sharpen_runs
TXT=/home/harsh/.local/share/uscreen-research/117/sharp_text.txt
python3 - <<'EOF'
import pathlib
lines = []
for i in range(60):
    lines.append(f"{i:02d} The quick brown fox jumps over the lazy dog 0123456789 ilI1| rnm WMW {{}}[]();:,.")
pathlib.Path("/home/harsh/.local/share/uscreen-research/117/sharp_text.txt").write_text("\n".join(lines))
EOF
zenity --text-info --title "UScreen sharpen test" --filename "$TXT" --width 900 --height 700 &
ZP=$!
sleep 3
WID=$(spawn-at query windows 2>/dev/null | grep "UScreen sharpen test" | awk "{print \$1}" | head -1)
echo "zenity pid $ZP window $WID"
spawn-at transform --id "$WID" --area unbounded --no-focus -p 2140 150 -s 1000 700
sleep 2
for mode in off sgsr bilinear; do
  adb shell setprop debug.uscreen.sharpen "$mode"
  adb shell am force-stop com.uscreen; sleep 1
  adb shell monkey -p com.uscreen -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
  sleep 12
  adb exec-out screencap -p > "$D/shot_$mode.png"
  echo "$mode shot $(stat -c %s "$D/shot_$mode.png")"
done
kill "$ZP"
adb shell setprop debug.uscreen.sharpen '""'
adb shell am force-stop com.uscreen; sleep 1
adb shell monkey -p com.uscreen -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
echo DONE
