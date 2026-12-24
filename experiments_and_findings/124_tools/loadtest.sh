#!/usr/bin/env bash
# Record 115 load test: plays a moving or scrolling picture full screen on the
# tablet's virtual screen (DVI-I-1), optionally moves the mouse over it, and
# prints what the capture pipeline and the laptop did during that time.
# Usage: loadtest.sh LABEL PATTERN(still|move|scroll) MOUSE(0|1) SECONDS
# Nothing is changed on the system; it only runs mpv and ydotool for SECONDS.
set -u
LABEL=${1:-run}; PATTERN=${2:-scroll}; MOUSE=${3:-0}; SECS=${4:-20}
OUT=$HOME/.local/share/uscreen-research/115/results.tsv
SCREEN=DVI-I-1
case $PATTERN in
  move)   SRC='av://lavfi:testsrc2=size=1280x800:rate=90' ;;
  scroll) SRC='av://lavfi:testsrc2=size=1280x2400:rate=90,crop=w=1280:h=800:x=0:y=mod(n*8\,1600)' ;;
  still)  SRC='av://lavfi:testsrc2=size=1280x800:rate=1' ;;
esac
SHELL_PID=$(pgrep -x gnome-shell | head -1)
HELPER_PID=$(pgrep -x evdi_helper | head -1)
# Record 124 fix: an empty id used to stop the script under set -u. Now the CPU reads 0 and the
# row is marked, so a run with GNOME Shell or the helper missing is visible instead of silent.
NOTE=""
[ -n "$SHELL_PID" ] || { echo "warning: gnome-shell is not running" >&2; NOTE="${NOTE}no-shell "; }
[ -n "$HELPER_PID" ] || { echo "warning: evdi_helper is not running" >&2; NOTE="${NOTE}no-helper "; }
T=/sys/devices/system/cpu/cpu0/thermal_throttle
ticks() { local p=${1:-}; [ -n "$p" ] && awk '{print $14+$15}' /proc/$p/stat 2>/dev/null || echo 0; }
maxtemp() { cat /sys/class/thermal/thermal_zone*/temp | sort -n | tail -1; }

timeout $((SECS+2)) mpv --no-config --really-quiet --no-audio --loop=inf --fs \
  --fs-screen-name=$SCREEN --screen-name=$SCREEN --title=uscreen-loadtest "$SRC" &
MPV=$!
sleep 2
if [ "$MOUSE" = 1 ]; then
  python3 $HOME/.local/share/uscreen-research/115/mouse.py $((SECS+1)) 90 &
  MOV=$!
  sleep 1.5
fi
START=$(date +%s); s0=$(ticks "$SHELL_PID"); h0=$(ticks "$HELPER_PID")
th0=$(cat $T/package_throttle_count); tt0=$(cat $T/package_throttle_total_time_ms)
tmax=0; mhz=0; n=0
while [ $(( $(date +%s) - START )) -lt "$SECS" ]; do
  t=$(maxtemp); [ "$t" -gt "$tmax" ] && tmax=$t
  m=$(grep MHz /proc/cpuinfo | awk '{s+=$4} END {printf "%d", s/NR}'); mhz=$((mhz+m)); n=$((n+1))
  sleep 1
done
END=$(date +%s); s1=$(ticks "$SHELL_PID"); h1=$(ticks "$HELPER_PID")
[ "$(pgrep -x gnome-shell | head -1)" = "$SHELL_PID" ] || NOTE="${NOTE}INVALID-shell-restarted "
th1=$(cat $T/package_throttle_count); tt1=$(cat $T/package_throttle_total_time_ms)
[ -n "${MOV:-}" ] && kill $MOV 2>/dev/null
wait $MPV 2>/dev/null
sleep 6
J=$(journalctl --user -u uscreen --since "@$((START+5))" --until "@$((END+1))" --no-pager -o cat)
G=$(echo "$J" | grep -oE '[0-9.]+ grabs/s' | awk '{s+=$1;n++} END {if(n) printf "%.1f", s/n; else print "-"}')
RR=$(echo "$J" | grep -oE 'req→ready avg [0-9.]+' | awk '{s+=$3;n++} END {if(n) printf "%.1f", s/n; else print "-"}')
GR=$(echo "$J" | grep -oE 'grab avg [0-9.]+' | awk '{s+=$3;n++} END {if(n) printf "%.1f", s/n; else print "-"}')
CV=$(echo "$J" | grep -oE 'conv avg [0-9.]+' | awk '{s+=$3;n++} END {if(n) printf "%.1f", s/n; else print "-"}')
E2E=$(echo "$J" | grep -oE 'TRUE E2E: [0-9.]+' | awk '{s+=$3;n++} END {if(n) printf "%.1f", s/n; else print "-"}')
HZ=$(getconf CLK_TCK)
SH=$(awk -v a=$s0 -v b=$s1 -v t=$((END-START)) -v hz=$HZ 'BEGIN{printf "%.0f", (b-a)/hz/t*100}')
HC=$(awk -v a=$h0 -v b=$h1 -v t=$((END-START)) -v hz=$HZ 'BEGIN{printf "%.0f", (b-a)/hz/t*100}')
[ -f "$OUT" ] || printf "time\tlabel\tpattern\tmouse\tsecs\tgrabs_s\treq_ready_ms\tgrab_ms\tconv_ms\te2e_p50_ms\tshell_cpu\thelper_cpu\tmax_temp_c\tthrottle_events\tthrottled_ms\tavg_mhz\n" > "$OUT"
LINE=$(printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s%%\t%s%%\t%s\t%s\t%s\t%s" \
  "$(date +%H:%M:%S)" "$LABEL${NOTE:+ [${NOTE% }]}" "$PATTERN" "$MOUSE" "$SECS" "$G" "$RR" "$GR" "$CV" "$E2E" "$SH" "$HC" \
  $((tmax/1000)) $((th1-th0)) $((tt1-tt0)) $((mhz/(n>0?n:1))))
echo "$LINE" >> "$OUT"
echo "$LINE"
