#!/bin/bash
# Record 117: logs pointer position and window list every 0.5 s (read-only).
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
end=$((SECONDS+$1))
while [ $SECONDS -lt $end ]; do
  echo "== $(date +%H:%M:%S.%N | cut -c1-12) $(spawn-at query pointer 2>&1 | tr "\n" " ")"
  spawn-at query windows 2>&1 | grep -i chrome
  sleep 0.5
done
