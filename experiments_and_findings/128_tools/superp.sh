#!/bin/bash
# Record 128: one Super+P path on the real desktop. It switches the laptop panel OFF (GNOME's "External only") until
# the fix or the safety timer switches it on again, so run it only with the user's agreement.
# Usage: superp.sh stop | kill | wait SECONDS
#   stop  Super+P, then `systemctl --user stop uscreen`, then start it again
#   kill  Super+P, then SIGKILL the daemon's main process (systemd restarts it)
#   wait  Super+P, then only watch: unplug the tablet yourself (unplug.sh) within a few seconds
# A transient timer puts the laptop layout back whatever happens: after 90 s, or SECONDS + 40 for "wait".
set -u
here=$(cd "$(dirname "$0")" && pwd)
state() { python3 -I "$here/mon.py" state; }
panel_primary() { state | grep -qE '^eDP-1 +builtin .* enabled primary=yes'; }
now() { date +%s.%N; }

safety=90
[ "$1" = wait ] && safety=$(($2 + 40))
systemd-run --user --quiet --unit=r128-restore --collect --on-active="$safety" /usr/bin/python3 -I "$here/mon.py" laptop ||
    { echo "could not arm the safety timer, not testing" >&2; exit 1; }
trap 'if panel_primary; then systemctl --user stop r128-restore.timer 2>/dev/null; fi' EXIT

echo "before:"; state
python3 -I "$here/mon.py" superp 2
sleep 2
echo "after Super+P:"; state
if panel_primary; then
    echo "RESULT: Super+P did not move the main screen, nothing tested"
    exit 2
fi

start=$(now)
case $1 in
stop) systemctl --user stop uscreen; limit=20 ;;
kill) systemctl --user kill --kill-whom=main -s KILL uscreen; limit=20 ;;
wait) limit=$2 ;;
*) echo "unknown path $1" >&2; exit 1 ;;
esac

result=FAIL
while (($(echo "$(now) - $start < $limit" | bc))); do
    if panel_primary; then
        result=PASS
        break
    fi
    sleep 0.3
done
echo "RESULT: $result after $(echo "$(now) - $start" | bc | cut -c1-5) s"
echo "after:"; state
journalctl --user -u uscreen --since "@${start%.*}" --no-pager -o cat | grep -i 'main screen\|reset-primary\|laptop' | sed 's/\x1b\[[0-9;]*m//g' | head -5
[ "$1" = stop ] && systemctl --user start uscreen
[ $result = PASS ]
