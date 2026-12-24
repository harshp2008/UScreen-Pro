#!/bin/bash
# Record 121: scroll the same text window on the laptop panel and on the tablet, and count
# the frames UScreen sends while it scrolls. Needs ANDROID_SERIAL. Closes its window at the end.
: "${ANDROID_SERIAL:?set ANDROID_SERIAL to the tablet serial}"
D=/home/harsh/.local/share/uscreen-research/121
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
seq 1 6000 | sed 's/$/  The quick brown fox jumps over the lazy dog, line for the scroll test of record 121./' > "$D/long.txt"
zenity --text-info --title="UScreen scroll test 121" --filename="$D/long.txt" --width=1300 --height=800 >/dev/null 2>&1 &
ZP=$!
sleep 3
WID=$(spawn-at query windows 2>/dev/null | grep "scroll test 121" | awk '{print $1}' | head -1)
echo "zenity pid $ZP window $WID"
place() { spawn-at transform --id "$WID" --area unbounded -p "$1" "$2" -s 1300 800 >/dev/null 2>&1; sleep 1.5; }
HELPER=$(pgrep -x evdi_helper | head -1)
for where in laptop tablet; do
  if [ "$where" = laptop ]; then place 310 140; else place 2006 141; fi
  sleep 2
  adb logcat -c
  python3 ~/.local/share/uscreen-research/117/fine.py 12 "$D/fine-$where.csv" &
  FP=$!
  start=$(date '+%Y-%m-%d %H:%M:%S')
  sleep 1
  python3 "$D/scroll_inject.py" "$where" 4
  wait $FP
  adb logcat -d | grep UScreenDecoder > "$D/$where.tablet.log"
  journalctl --user -u uscreen --since "$start" --no-pager | grep -E "TRUE E2E|fps" > "$D/$where.host.log"
  echo "$where done $start"
done
kill $ZP 2>/dev/null
echo ALLDONE
