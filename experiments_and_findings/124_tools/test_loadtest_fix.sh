#!/usr/bin/env bash
# Record 124: check the loadtest.sh set -u fix without starting mpv.
set -u
F=$HOME/.local/share/uscreen-research/115/loadtest.sh
bash -n "$F" && echo "syntax ok"
eval "$(grep '^ticks()' "$F")"
echo "empty id -> $(ticks "")"
echo "missing id -> $(ticks 999999999)"
echo "gnome-shell -> $(ticks "$(pgrep -x gnome-shell | head -1)") ticks"
LABEL=run; NOTE="no-helper "
echo "label -> ${LABEL}${NOTE:+ [${NOTE% }]}"
NOTE=""
echo "label clean -> ${LABEL}${NOTE:+ [${NOTE% }]}"
# the old line, for comparison: stops with 'unbound variable'
( old() { awk '{print $14+$15}' /proc/$1/stat 2>/dev/null || echo 0; }; old ) 2>&1 | head -1
