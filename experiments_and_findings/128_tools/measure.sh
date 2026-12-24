#!/bin/bash
# Record 128: the numbers record 107 took, for whichever build of the daemon is running. Needs a USB tablet and an
# unlocked desktop; moves the mouse by itself for about 70 s. Writes $RESULTS/LABEL.txt (default: results/ here).
# Usage: measure.sh LABEL [SYSTEMD_USER_UNIT]
set -u
here=$(cd "$(dirname "$0")" && pwd)
label=$1
unit=${2:-uscreen}
bin=${BIN:-$HOME/.local/bin/uscreen} # the doctor to run: match it to the running daemon
serial=${TABLET:-$(adb devices | awk '$2=="device" && $1 !~ /:/ {print $1; exit}')}
[ -n "$serial" ] || { echo "no tablet on USB" >&2; exit 1; }
results=${RESULTS:-$here/results}
mkdir -p "$results"
out="$results/$label.txt"

# Harsh's work-queue rule: tell other runs to stay quiet while timing.
quiet="$HOME/.local/share/work-queue/QUIET"
mkdir -p "${quiet%/*}"
# Replace the flag by copy, keeping the previous value beside it, instead of truncating it in place.
set_quiet() {
    local tmp
    tmp=$(mktemp)
    echo "$1" >>"$tmp"
    [ -f "$quiet" ] && cp -f -- "$quiet" "$quiet.bak"
    cp -f -- "$tmp" "$quiet"
    rm -f -- "$tmp"
}
# Another run may hold the flag already: at the end put its value back (if still in the future), and leave the flag
# alone if someone else changed it while this measurement ran.
before=$(cat "$quiet" 2>/dev/null || echo 0)
mine=$(($(date +%s) + 10800))
restore_quiet() {
    [ "$(cat "$quiet" 2>/dev/null)" = "$mine" ] || return 0
    if [ "$before" -gt "$(date +%s)" ]; then set_quiet "$before"; else set_quiet 0; fi
}
trap restore_quiet EXIT
set_quiet "$mine"

clean() { sed -e 's/\x1b\[[0-9;]*m//g' -e "s/$serial/<tablet>/g" | tr '\r' '\n'; }
{
    echo "== $label, $(date '+%F %T %Z')"
    uname -a | sed "s/ $(uname -n) / <host> /"
    lscpu | grep -E '^(Model name|CPU\(s\))'
    free -h | head -2
    lspci | grep -i vga
    echo "load: $(uptime | sed 's/.*load average: //'); claude processes: $(pgrep -c claude)"
    echo "power profile: $(powerprofilesctl get); quiet flag already held until: $(date -d "@$before" "+%T")"
    echo "busiest: $(ps -eo pcpu,comm --sort=-pcpu | sed -n 2,6p | tr -s "\n " " ")"
    echo "daemon: $("$bin" --version)"
    for p in com.uscreen com.harshp2008.uscreenpro; do
        echo "tablet $p: $(adb -s "$serial" shell dumpsys package "$p" | grep -m1 -o 'versionName=.*')"
    done
    python3 -I "$here/mon.py" state
    sleep 3
    start=$(date '+%F %T')
    tablet_start=$(adb -s "$serial" shell date "'+%m-%d %H:%M:%S.000'" | tr -d '\r')
    for run in 1 2 3; do
        echo "-- doctor --latency --secs 10, run $run"
        "$bin" doctor --latency --secs 10 2>&1
        sleep 6
    done
    echo "-- doctor --latency --sparse --secs 10"
    "$bin" doctor --latency --sparse --secs 10 2>&1
    sleep 6
    echo "-- sweep2.py 16 4 (cursor on the tablet)"
    python3 -I "$here/sweep2.py" 16 4
    sleep 6
    echo "-- tablet cursor layer"
    adb -s "$serial" logcat -d -T "$tablet_start" -s CursorLayer:I | grep 'moves ' | sed 's/.*CursorLayer: //'
    echo "-- daemon journal ($unit)"
    journalctl --user -u "$unit" --since "$start" --no-pager -o cat | grep -E 'grabs/s|TRUE E2E|WARN|ERROR'
    echo "load after: $(uptime | sed 's/.*load average: //')"
} 2>&1 | clean >"$out"
echo "wrote $out"
