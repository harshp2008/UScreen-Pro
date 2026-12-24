#!/bin/bash
# Record 128: idle frame rate of the 18 Dec build (the backup copy), then the installed build back.
# Usage: oldidle.sh TABLET_SERIAL [MIN_LAPTOP_IDLE_SECONDS [COMMAND...]]
# With a COMMAND, runs that instead of the idle sample while the old build is live.
# The tablet's stream restarts twice. Does nothing unless the laptop has had no input for that long.
set -u
serial=$1
min_idle=${2:-300}
here=$(cd "$(dirname "$0")" && pwd)
backup=$HOME/.local/share/uscreen-backups/before-alpha2-20261224

idle_ms=$(busctl --user call org.gnome.Mutter.IdleMonitor /org/gnome/Mutter/IdleMonitor/Core org.gnome.Mutter.IdleMonitor GetIdletime | awk '{print $2}')
[ "${idle_ms:-0}" -ge $((min_idle * 1000)) ] || { echo "laptop in use (idle ${idle_ms:-?} ms): not swapping builds" >&2; exit 3; }

restore() {
    systemctl --user stop uscreen-r128-old 2>/dev/null
    systemctl --user start uscreen
    adb -s "$serial" shell am force-stop com.uscreen
    adb -s "$serial" shell am start -n com.harshp2008.uscreenpro/com.uscreen.MainActivity | head -1
}
trap restore EXIT

systemctl --user stop uscreen
systemd-run --user --quiet --unit=uscreen-r128-old --collect -p Nice=5 -p CPUWeight=50 -p OOMScoreAdjust=300 \
    "$backup/uscreen" --helper "$backup/evdi_helper" start
adb -s "$serial" shell am force-stop com.harshp2008.uscreenpro
adb -s "$serial" shell am start -n com.uscreen/.MainActivity | head -1
sleep 45
journalctl --user -u uscreen-r128-old --since "-15 s" --no-pager -o cat | sed 's/\x1b\[[0-9;]*m//g' |
    grep -E "decode\+render" | tail -1 | cut -c28-200
if [ $# -gt 2 ]; then
    "${@:3}" # another measurement, run while the old build is live
else
    "$here/idlefps.sh" "18 Dec build (686a829), quiet attempt" 40 uscreen-r128-old
fi
