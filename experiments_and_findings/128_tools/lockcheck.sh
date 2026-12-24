#!/bin/bash
# Record 128: a program that build-all.sh leaves running must not keep a lock its caller took with flock.
# Takes build-all.sh's own launch_detached function, starts a sleeper under flock with it, and asks for the lock.
set -u
repo=$(cd "$(dirname "$0")/../.." && pwd)
box=$(mktemp -d /tmp/w11c-sandbox.XXXXXX)
cleanup() {
    [ -f "$box/pid" ] && kill "$(cat "$box/pid")" 2>/dev/null
    findmnt "$box" >/dev/null 2>&1 || rm -rf -- "$box"
}
trap cleanup EXIT

fn=$(sed -n '/^launch_detached() {/,/^}/p' "$repo/build-all.sh")
[ -n "$fn" ] || { echo "FAIL: launch_detached not found in build-all.sh"; exit 1; }
cp /usr/bin/sleep "$box/r128sleeper"

for how in plain launch_detached; do
    if [ "$how" = plain ]; then
        flock "$box/$how.lock" bash -c "nohup setsid '$box/r128sleeper' 20 >/dev/null 2>&1 &"
    else
        flock "$box/$how.lock" bash -c "$fn
launch_detached '$box/r128sleeper' 20"
    fi
    sleep 0.5
    pgrep -n -x r128sleeper >>"$box/$how.pid"
    cat "$box/$how.pid" >"$box/pid"
    if flock -n "$box/$how.lock" true; then echo "$how: lock free"; result=free; else echo "$how: lock still held"; result=held; fi
    echo "$result" >>"$box/$how.result"
    kill "$(cat "$box/$how.pid")"
    sleep 0.5
done

if [ "$(cat "$box/plain.result")" = held ] && [ "$(cat "$box/launch_detached.result")" = free ]; then
    echo PASS
else
    echo FAIL
    exit 1
fi
