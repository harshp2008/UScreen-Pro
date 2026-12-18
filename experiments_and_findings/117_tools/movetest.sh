#!/bin/bash
# Record 117: scripted window moves laptop->tablet and back, to see whether the
# lag depends on direction. Moves one window in small steps (not a pointer drag).
# Usage: movetest.sh <window-id> <label> <rounds>
export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland
id=$1; label=$2; rounds=${3:-2}
marks=$HOME/.local/share/uscreen-research/117/marks-$label.txt
: > "$marks"
mv1() { spawn-at transform --id "$id" --area unbounded --no-focus --no-wait -p "$1" 100 -s 900 760 >/dev/null 2>&1; }
mark() { echo "$(date +%H:%M:%S.%N | cut -c1-12) $1" >> "$marks"; }
mv1 200; sleep 3
for r in $(seq 1 "$rounds"); do
  mark "r$r L2T start"
  for i in $(seq 0 80); do mv1 $((200 + i * 25)); sleep 0.1; done
  mark "r$r L2T end"; sleep 10
  mark "r$r T2L start"
  for i in $(seq 0 80); do mv1 $((2200 - i * 25)); sleep 0.1; done
  mark "r$r T2L end"; sleep 10
done
mark done
