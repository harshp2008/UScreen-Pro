#!/bin/bash
# Record 128: the stream's frame rate with no input and a still desktop, with what the laptop was doing meanwhile.
# Reads the daemon's own 5 s log lines; changes nothing. Usage: idlefps.sh LABEL [SECONDS] [SYSTEMD_USER_UNIT]
set -u
label=$1
secs=${2:-40}
unit=${3:-uscreen}
helper=$(pgrep -x evdi_helper | head -1)
daemon=$(pgrep -x uscreen | head -1)
[ -n "$helper" ] && [ -n "$daemon" ] || { echo "no daemon or display helper running" >&2; exit 1; }
gt=$(ls -d /sys/class/drm/card*/gt/gt0 2>/dev/null | head -1)
tick=$(getconf CLK_TCK)

ticks() { awk '{print $14+$15}' "/proc/$1/stat"; }
cpu_total() { awk '/^cpu /{busy=$2+$3+$4+$7+$8+$9; print busy, busy+$5+$6}' /proc/stat; }
rc6() { cat "$gt/rc6_residency_ms"; }

start=$(date '+%F %T')
h0=$(ticks "$helper"); d0=$(ticks "$daemon"); read -r b0 t0 < <(cpu_total); r0=$(rc6); n0=$(date +%s%3N)
freqs=()
for _ in $(seq "$secs"); do
    freqs+=("$(cat "${gt%/gt/gt0}/gt_act_freq_mhz")")
    sleep 1
done
h1=$(ticks "$helper"); d1=$(ticks "$daemon"); read -r b1 t1 < <(cpu_total); r1=$(rc6); n1=$(date +%s%3N)
log=$(journalctl --user -u "$unit" --since "$start" --no-pager -o cat | tr '\r' '\n' | sed 's/\x1b\[[0-9;]*m//g')

# Median of the numbers that PATTERN captures in the log lines.
median() {
    sed -nE "s/$1/\1/p" <<<"$log" | sort -g | awk '{v[NR]=$1} END {if (NR) print v[int((NR+1)/2)]; else print "-"}'
}
per_s() { awk -v n="$1" 'BEGIN {if (n == "-") print "-"; else printf "%.1f", n / 5}'; }

echo "== $label, $(date '+%F %T')"
echo "helper: nice $(ps -o ni= -p "$helper" | tr -d ' '), $(tr '\0' '\n' </proc/"$helper"/cmdline | grep -A1 -x -- '--fps' | tail -1) fps asked, mode $(tr '\0' '\n' </proc/"$helper"/cmdline | grep -o '[0-9]*x[0-9]*@[0-9]*' | head -1)"
echo "frames encoded/s: $(per_s "$(median '.*Encoder: ([0-9]+) access units.*')")"
echo "frames shown by the tablet/s: $(per_s "$(median '.*encode→display:.*\(([0-9]+) samples.*')")"
echo "new desktop pictures grabbed/s: $(median '.*\[evdi-helper\] ([0-9.]+) grabs.*')"
echo "cpu: load $(cut -d' ' -f1-3 /proc/loadavg), all cores busy $(((b1 - b0) * 100 / (t1 - t0)))%"
echo "helper cpu: $(((h1 - h0) * 100000 / tick / (n1 - n0)))% of one core; daemon: $(((d1 - d0) * 100000 / tick / (n1 - n0)))%"
echo "gpu: busy $((100 - (r1 - r0) * 100 / (n1 - n0)))% (not in RC6), median clock $(printf '%s\n' "${freqs[@]}" | sort -n | sed -n "$(((secs + 1) / 2))p") MHz"
echo "power profile: $(powerprofilesctl get); busiest: $(ps -eo pcpu,ni,comm --sort=-pcpu | sed -n 2,5p | awk '{printf "%s %s%% (nice %s), ", $3, $1, $2}')"
