#!/bin/bash
# Record 129: the original UScreen and UScreen Pro side by side, on this laptop and tablet, with the same settings.
#
# Usage: side_by_side.sh [RUNS] [MIN_LAPTOP_IDLE_SECONDS]
#   UPSTREAM=dir   the original's unpacked release tarball (run from there, nothing installed system-wide)
#   TABLET=serial  RESULTS=dir
#
# The two builds take turns, one run each, RUNS times. Before it starts, the original's tablet app must be
# installed as com.uscreen (this script installs and removes nothing). The original's daemon gets a throwaway
# HOME with a copy of the settings, so it cannot touch yours. It moves the pointer and restarts the stream:
# it refuses to start while the laptop is being used. It puts the installed UScreen Pro back at the end.
# Run it as `flock -o ~/.local/share/cc-prompts/main-build.lock side_by_side.sh` where other work may start a
# compile: each run also waits for a load below 5.
#
# What is measured, per run:
#   fps_still / fps_drag   frames the tablet's video surface presented per second (SurfaceFlinger timestats),
#                          with a still test card, and with a window-sized block moving on it
#   cursor_fps             distinct pictures per second in a tablet screen recording while the mouse circles
#   lat_p50 / lat_p95      each daemon's own report during that circling (original: encode to ack;
#                          Pro: encode to display)
#   host_cpu / host_gpu    everything in the daemon's service, while the block moves (% of one core; % of time the
#                          GPU's engines were busy for it)
#   app_cpu                the tablet app, same interval (% of one core)
#   reconnect_*_s          from restarting USB debugging on the tablet to the first video frame: still screen, and
#                          with the pointer moving ("-": none within about 30 s)
set -u
runs=${1:-3}
min_idle=${2:-300}
here=$(cd "$(dirname "$0")" && pwd)
serial=${TABLET:-$(adb devices | awk '$2=="device" && $1 !~ /:/ {print $1; exit}')}
upstream=${UPSTREAM:-$HOME/.local/share/uscreen-research/upstream/v1.2.22/x/uscreen-1.2.22}
results=${RESULTS:-$here/results}
pro_app=com.harshp2008.uscreenpro
pro_activity=$pro_app/com.uscreen.MainActivity
orig_app=com.uscreen
orig_activity=$orig_app/.MainActivity
quiet=$HOME/.local/share/work-queue/QUIET

idle_ms() {
    busctl --user call org.gnome.Mutter.IdleMonitor /org/gnome/Mutter/IdleMonitor/Core \
        org.gnome.Mutter.IdleMonitor GetIdletime | awk '{print $2}'
}
[ -n "$serial" ] || { echo "no tablet" >&2; exit 1; }
[ -x "$upstream/bin/uscreen" ] || { echo "no original build in $upstream" >&2; exit 1; }
[ "$(idle_ms)" -ge $((min_idle * 1000)) ] || { echo "the laptop is being used: not starting" >&2; exit 3; }
aapt=$(ls -d "$HOME"/Android/Sdk/build-tools/*/aapt2 2>/dev/null | tail -1)
want=$("$aapt" dump badging "$upstream/uscreen.apk" | sed -nE "s/^package: .*versionName='([^']*)'.*/\1/p")
have=$(adb -s "$serial" shell dumpsys package $orig_app | awk -F= '/versionName=/{print $2; exit}' | tr -d '\r')
[ "$want" = "$have" ] || { echo "install $upstream/uscreen.apk first (tablet has ${have:-nothing}, need $want)" >&2; exit 1; }

box=$(mktemp -d /tmp/w11c-sandbox.XXXXXX)
mkdir -p "$box/home/.config/uscreen" "$box/home/.local/share/uscreen" "$results"
cp "$HOME/.config/uscreen/config.toml" "$box/home/.config/uscreen/"
cp "$upstream/uscreen.apk" "$box/home/.local/share/uscreen/app-debug.apk"
out=$results/side-by-side.txt
raw=$box/values
: >>"$raw"
quiet_before=$(cat "$quiet" 2>/dev/null || echo 0)
card_pid=""

say() { echo "$*" | tee -a "$out"; }
set_quiet() { echo "$1" >>"$box/quiet.$2" && cp -f "$box/quiet.$2" "$quiet"; }

card_stop() {
    [ -n "$card_pid" ] || return 0
    echo quit >"$box/mode"
    for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$card_pid" 2>/dev/null || break; sleep 0.3; done
    kill "$card_pid" 2>/dev/null
    card_pid=""
}

stop_daemons() {
    systemctl --user stop uscreen-upstream 2>/dev/null
    systemctl --user stop uscreen
    adb -s "$serial" shell am force-stop $orig_app
    adb -s "$serial" shell am force-stop $pro_app
}

finish() {
    card_stop
    stop_daemons
    systemctl --user start uscreen
    adb -s "$serial" shell am start -n $pro_activity >/dev/null
    adb -s "$serial" shell dumpsys SurfaceFlinger --timestats -disable >/dev/null
    adb -s "$serial" shell rm -f /sdcard/uscreen-129.mp4
    set_quiet "$quiet_before" restore
    findmnt "$box" >/dev/null 2>&1 || rm -rf -- "$box"
    echo "installed UScreen Pro is running again"
}
trap finish EXIT
set_quiet $(($(date +%s) + 3600)) run

stats_clear() { adb -s "$serial" shell dumpsys SurfaceFlinger --timestats -enable -clear >/dev/null; }
# Frames presented by the video surface(s) of app $1 since the last clear.
video_frames() {
    adb -s "$serial" shell dumpsys SurfaceFlinger --timestats -dump | tr -d '\r' |
        awk -v want="SurfaceView[$1/" '/^layerName = /{on=index($0, want) > 0} on && /^totalFrames = /{n+=$3} END {print n+0}'
}
now() { date +%s.%N; }
per_s() { awk -v n="$1" -v a="$2" -v b="$3" 'BEGIN {printf "%.1f", n / (b - a)}'; }

# The daemon's processes, their CPU time (microseconds) and GPU engine time (nanoseconds).
cgroup_of() { echo "/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value "$1")"; }
cpu_us() { awk '/^usage_usec/{print $2}' "$(cgroup_of "$1")/cpu.stat"; }
gpu_ns() {
    local pid
    for pid in $(cat "$(cgroup_of "$1")/cgroup.procs"); do
        cat /proc/"$pid"/fdinfo/* 2>/dev/null
    done | awk '/^drm-client-id:/{id=$2} /^drm-engine-/ && !/capacity/ {v[id" "$1]=$2} END {for (k in v) s+=v[k]; printf "%d\n", s}'
}
app_ticks() {
    local pid
    pid=$(adb -s "$serial" shell pidof "$1" | tr -d '\r' | awk '{print $1}')
    adb -s "$serial" shell cat "/proc/$pid/stat" | awk '{print $14 + $15}'
}

# start_build original|pro: its daemon and its app; returns once video arrives.
start_build() {
    stop_daemons
    if [ "$1" = original ]; then
        unit=uscreen-upstream
        app=$orig_app
        systemd-run --user --quiet --unit=$unit --collect -p Nice=5 -p CPUWeight=50 -p OOMScoreAdjust=300 \
            --setenv=HOME="$box/home" "$upstream/bin/uscreen" --helper "$upstream/bin/evdi_helper" start
        activity=$orig_activity
    else
        unit=uscreen
        app=$pro_app
        activity=$pro_activity
        systemctl --user start $unit
    fi
    sleep 3
    adb -s "$serial" shell am start -n "$activity" >/dev/null
    stats_clear
    for _ in $(seq 60); do
        sleep 1
        [ "$(video_frames $app)" -gt 20 ] && break
    done
    sleep 15
    connector=$(python3 -I "$here/../128_tools/mon.py" state | awk '$2=="USC" {print $1; exit}')
    python3 -I "$here/../128_tools/mon.py" state | grep -q "^eDP-1 .* enabled primary=yes" ||
        { say "STOP: the laptop screen is no longer the primary one"; exit 1; }
}

one_run() {
    local build=$1 run=$2 a b n c0 c1 g0 g1 t0 t1 since sweep rec
    # A compile running next to the test skews every number, and a busy enough laptop makes UScreen's safety
    # check take the tablet's screen away. Wait for calm (at most 10 minutes).
    for _ in $(seq 60); do
        [ "$(awk '{print int($1)}' /proc/loadavg)" -lt 5 ] && ! pgrep -x rustc >/dev/null && break
        sleep 10
    done
    start_build "$build"
    say "-- $build, run $run: $(python3 -I "$here/../128_tools/mon.py" state | grep " USC " | grep -o "mode=[^ ]*"), load $(cut -d' ' -f1-3 /proc/loadavg)"

    echo static >"$box/mode"
    python3 -I "$here/testcard.py" "$connector" "$box/mode" >>"$box/card-$build-$run.log" 2>&1 &
    card_pid=$!
    sleep 4
    grep -q "on $connector fullscreen=True" "$box/card-$build-$run.log" || { say "STOP: the test card is not up"; exit 1; }

    stats_clear; a=$(now); sleep 10; n=$(video_frames $app); b=$(now)
    echo "$build fps_still $(per_s "$n" "$a" "$b")" >>"$raw"

    echo moving >"$box/mode"; sleep 2
    c0=$(cpu_us $unit); g0=$(gpu_ns $unit); t0=$(app_ticks $app); stats_clear; a=$(now)
    sleep 10
    n=$(video_frames $app); b=$(now); c1=$(cpu_us $unit); g1=$(gpu_ns $unit); t1=$(app_ticks $app)
    echo "$build fps_drag $(per_s "$n" "$a" "$b")" >>"$raw"
    awk -v b="$build" -v c=$((c1 - c0)) -v g=$((g1 - g0)) -v t=$((t1 - t0)) -v s="$a" -v e="$b" 'BEGIN {
        d = e - s
        printf "%s host_cpu %.1f\n%s host_gpu %.1f\n%s app_cpu %.1f\n", b, c / d / 1e4, b, g / d / 1e7, b, t / d}' >>"$raw"

    # Where the tablet app's CPU goes while the block moves (first run only, outside the measured interval).
    [ "$run" = 1 ] && { echo "== $build"; adb -s "$serial" shell "top -H -b -n 1 -m 12 -p \$(pidof $app)" |
        tr -d '\r' | grep -vE "^(Mem|Swap|[0-9]+%cpu)"; } >>"$results/threads.txt"

    echo static >"$box/mode"; sleep 1
    since=$(date '+%F %T')
    python3 -I "$here/../128_tools/sweep2.py" 16 4 >>"$box/sweep.log" 2>&1 &
    sweep=$!
    sleep 5
    rec=$box/rec-$build-$run.mp4
    adb -s "$serial" shell screenrecord --time-limit 8 --size 1280x800 --bit-rate 20000000 /sdcard/uscreen-129.mp4
    adb -s "$serial" pull /sdcard/uscreen-129.mp4 "$rec" >/dev/null
    wait "$sweep"
    # A picture counts when it differs from the one before, below the app's own statistics line.
    n=$(ffmpeg -hide_banner -i "$rec" -vf "crop=iw:ih-60:0:60,tblend=all_mode=difference,signalstats,metadata=print:key=lavfi.signalstats.YMAX:file=-" -f null - 2>/dev/null |
        awk -F= '/YMAX=/ && $2 > 40 {n++} END {print n+0}')
    echo "$build cursor_fps $(awk -v n="$n" 'BEGIN {printf "%.1f", n / 8}')" >>"$raw"
    # One still from the first recording, to check by eye that it shows the test card and nothing over it.
    [ "$run" = 1 ] && ffmpeg -hide_banner -loglevel error -y -ss 4 -i "$rec" -frames:v 1 "$results/still-$build.png"
    journalctl --user -u "$unit" --since "$since" --no-pager -o cat | sed 's/\x1b\[[0-9;]*m//g' |
        sed -nE 's/.*Latency encode[^:]*: p50 ([0-9.]+) ?ms +p95 ([0-9.]+) ?ms.*/\1 \2/p' >"$box/lat"
    for c in 1:lat_p50 2:lat_p95; do
        echo "$build ${c#*:} $(awk -v c="${c%:*}" '{print $c}' "$box/lat" | sort -g | awk '{v[NR]=$1} END {print NR ? v[int((NR+1)/2)] : "-"}')" >>"$raw"
    done
    card_stop

    # A still desktop first, then the same with the pointer moving on the tablet's screen.
    echo "$build reconnect_still_s $(reconnect)" >>"$raw"
    python3 -I "$here/../128_tools/sweep2.py" 40 4 >>"$box/sweep.log" 2>&1 &
    sweep=$!
    sleep 4
    echo "$build reconnect_moving_s $(reconnect)" >>"$raw"
    wait "$sweep"
    grep "^$build " "$raw" | tail -11 | awk '{printf "%s=%s  ", $2, $3} END {print ""}' | tee -a "$out"
}

# Seconds from restarting USB debugging on the tablet until the video surface shows a frame, or "-" after about 30 s.
reconnect() {
    local a
    a=$(now)
    adb -s "$serial" usb >/dev/null
    sleep 1
    adb -s "$serial" wait-for-device
    stats_clear
    for _ in $(seq 120); do
        if [ "$(video_frames $app)" -gt 0 ]; then
            awk -v a="$a" -v b="$(now)" 'BEGIN {printf "%.1f\n", b - a}'
            return
        fi
        sleep 0.25
    done
    echo -
}

say "== side by side, $(date '+%F %T'), original $want, Pro $("$HOME/.local/bin/uscreen" --version | awk '{print $2}')"
say "$(uname -srm); load $(cut -d' ' -f1-3 /proc/loadavg); claude processes $(pgrep -c claude); power profile $(powerprofilesctl get)"
for run in $(seq "$runs"); do
    one_run original "$run"
    one_run pro "$run"
done

say "== medians of $runs runs"
say "$(printf '%-20s %10s %10s' metric original pro)"
for m in fps_still fps_drag cursor_fps lat_p50 lat_p95 host_cpu host_gpu app_cpu reconnect_still_s reconnect_moving_s; do
    median() { awk -v b="$1" -v m="$m" '$1==b && $2==m && $3!="-" {print $3}' "$raw" | sort -g | awk '{v[NR]=$1} END {print NR ? v[int((NR+1)/2)] : "-"}'; }
    say "$(printf '%-20s %10s %10s' "$m" "$(median original)" "$(median pro)")"
done
