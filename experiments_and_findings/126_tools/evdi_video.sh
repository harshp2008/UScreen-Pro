#!/bin/bash
# Record 126 comparison: the same mpv test picture full screen on today's EVDI tablet screen
# (DVI-I-1), 15 s. Reads gnome-shell CPU, throttle count, package temperature, and the UScreen
# daemon's own frame and latency lines for that window. Changes nothing in UScreen.
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
pid=$(pgrep -x gnome-shell | head -1)
hz=$(getconf CLK_TCK)
pkg=""
for z in /sys/class/thermal/thermal_zone*; do [ "$(cat $z/type)" = x86_pkg_temp ] && pkg=$z/temp; done
ticks() { awk '{print $14+$15}' /proc/$pid/stat; }
thr() { cat /sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count; }
measure() {  # name seconds
  local c0 t0 th0 tp0 c1
  c0=$(ticks); th0=$(thr); tp0=$(cat $pkg); t0=$(date +%s.%N)
  sleep "$2"
  c1=$(ticks)
  echo "$1: gnome-shell $(echo "($c1-$c0)/$hz/($(date +%s.%N)-$t0)*100" | bc -l | cut -c1-5)%  throttle +$(( $(thr)-th0 ))  pkg $((tp0/1000))->$(( $(cat $pkg)/1000 ))C"
}
measure "evdi idle (no video)" 10
since=$(date '+%Y-%m-%d %H:%M:%S')
mpv --no-config --really-quiet --no-audio --loop=inf --fs --fs-screen-name=DVI-I-1 \
    --screen-name=DVI-I-1 --title=uscreen-r126-evdi av://lavfi:testsrc2=size=1280x800:rate=120 &
mp=$!
sleep 3
since=$(date '+%Y-%m-%d %H:%M:%S')
measure "evdi video" 15
kill $mp; wait $mp 2>/dev/null
echo "--- UScreen log during the video window (from $since)"
journalctl --user -u uscreen --since "$since" --no-pager | grep -E "encode:|Latency|decode\+render|grabs/s" | sed 's/^.*uscreen\[[0-9]*\]: //'
