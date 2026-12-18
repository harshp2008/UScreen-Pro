#!/bin/bash
# Record 126 run set. 20 s rest between runs so heat from one run carries over less.
cd ~/.local/share/uscreen-research/126
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
for spec in "90" "120" "144" "240" "90 dmabuf" "120 dmabuf" "144 dmabuf"; do
  set -- $spec
  echo "=== $(date +%H:%M:%S) ask $1 ${2:-shm}"
  timeout 60 python3 probe3.py 1472 920 "$1" 10 ${2:-}
  sleep 20
done
echo "=== done $(date +%H:%M:%S)"
