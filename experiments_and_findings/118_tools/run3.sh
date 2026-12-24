#!/bin/bash
# Record 117 round 3: one scale configuration, real Super+drag of the Chrome
# window laptop->tablet and back, 3 rounds, with fine.py and the helper journal.
# Usage: run3.sh LABEL LAPTOP_SCALE TABLET_SCALE LAPX LAPY TABX TABY
set -e
cd ~/.local/share/uscreen-research/117
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
label=$1; ls=$2; ts=$3
python3 layout.py "$ls" "$ts" > "layout-$label.txt"
read -r _ W H < <(grep '^stage' "layout-$label.txt")
sleep 3
id=$(spawn-at query windows | awk '/google-chrome/ {print $1; exit}')
spawn-at restore --id "$id" >/dev/null 2>&1 || true
sleep 1
spawn-at transform --id "$id" --area unbounded --no-focus -p 0 40 -s 760 700 >/dev/null 2>&1
sleep 4
spawn-at query windows | grep google-chrome >> "layout-$label.txt"
start=$(date '+%Y-%m-%d %H:%M:%S')
echo "start $start W $W H $H" >> "layout-$label.txt"
python3 fine.py 150 "fine-$label.csv" &
fp=$!
sleep 2
python3 vdrag3.py "$label" 3 "$W" "$H" "$4" "$5" "$6" "$7"
sleep 3
wait $fp || true
journalctl --user --since "$start" --no-pager -o short-precise > "journal-$label.txt"
spawn-at query windows | grep google-chrome >> "layout-$label.txt"
echo "finished $(date +%T)" >> "layout-$label.txt"
