#!/bin/bash
# Record 128: the kill patterns of build-all.sh and scripts/rca56_guarded_test.sh must match only the real programs.
# Matches with pgrep (the same selection as pkill), so nothing is killed. A decoy process mentions every name in its
# command line; stand-ins are copies of sleep that carry the real program names.
set -u
box=$(mktemp -d /tmp/w11c-sandbox.XXXXXX)
pids=()
cleanup() {
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done
    findmnt "$box" >/dev/null 2>&1 || rm -rf -- "$box"
}
trap cleanup EXIT

python3 -I -c 'import time; time.sleep(30)' \
    "notes: uscreen-pro-gui uscreen start evdi_helper ffmpeg -i /run/user/1000/uscreen/capture.fifo" &
decoy=$!
pids+=("$decoy")

stand_in() { # NAME: a process called NAME
    cp /usr/bin/sleep "$box/$1"
    "$box/$1" 30 &
    last=$!
    pids+=("$last")
}
stand_in uscreen-pro-gui; gui=$last
stand_in evdi_helper; helper=$last
stand_in uscreen; daemon=$last
bash -c 'exec -a "/usr/bin/ffmpeg -i /run/user/1000/uscreen/capture.fifo" sleep 30' &
encoder=$!
pids+=("$encoder")
sleep 0.5

fail=0
check() { # LABEL EXPECTED_PID PGREP_ARGS...
    local label=$1 want=$2 found
    shift 2
    found=$(pgrep "$@")
    if ! grep -qx "$want" <<<"$found"; then echo "FAIL $label: the real process was not matched"; fail=1; fi
    if grep -qx "$decoy" <<<"$found"; then echo "FAIL $label: the process that only mentions the name was matched"; fail=1; fi
    echo "checked $label: pgrep $*"
}
check "desktop app" "$gui" -x uscreen-pro-gui
check "display helper" "$helper" -x evdi_helper
check "daemon" "$daemon" -x uscreen
check "encoder" "$encoder" -f '^([^ ]*/)?ffmpeg .*uscreen'
# The old pattern, to show the decoy is a real test.
pgrep -f uscreen-pro-gui | grep -qx "$decoy" && echo "old pattern (-f uscreen-pro-gui) matches the decoy, as expected"
if [ $fail = 0 ]; then echo PASS; else echo FAIL; fi
exit $fail
