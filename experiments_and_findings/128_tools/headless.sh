#!/bin/bash
# Run the ignored "headless Mutter" test of the main-screen planner against a private Mutter: its own D-Bus, its own
# XDG directories, two virtual monitors. The real session's screens are not touched.
# Run as: experiments_and_findings/128_tools/headless.sh   (builds the host tests first)
set -e
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
bin=$(cargo test -j 4 -p uscreen --no-run --message-format=json 2>/dev/null |
    python3 -I -c 'import json,sys
for line in sys.stdin:
    m=json.loads(line)
    if m.get("reason")=="compiler-artifact" and m.get("executable") and m["profile"]["test"]: print(m["executable"])' | tail -1)
[ -x "$bin" ] || { echo "test binary not found" >&2; exit 1; }

sandbox=$(mktemp -d /tmp/w11c-sandbox.XXXXXX)
cleanup() {
    if findmnt -rn -o TARGET | grep -q "^$sandbox"; then
        echo "something is mounted under $sandbox, leaving it" >&2
    else
        rm -rf -- "$sandbox"
    fi
}
trap cleanup EXIT
mkdir -p "$sandbox"/{config,data,cache,run}
chmod 700 "$sandbox/run"

env XDG_CONFIG_HOME="$sandbox/config" XDG_DATA_HOME="$sandbox/data" XDG_CACHE_HOME="$sandbox/cache" \
    XDG_RUNTIME_DIR="$sandbox/run" R128_HEADLESS=1 BIN="$bin" LOG="$sandbox/mutter.log" \
    dbus-run-session -- bash -c '
        unset DISPLAY WAYLAND_DISPLAY
        mutter --headless --wayland --no-x11 --wayland-display r128 \
            --virtual-monitor 1920x1080 --virtual-monitor 1472x920 >>"$LOG" 2>&1 &
        mutter_pid=$!
        for _ in $(seq 50); do
            busctl --user status org.gnome.Mutter.DisplayConfig >/dev/null 2>&1 && break
            sleep 0.2
        done
        "$BIN" --ignored --exact --nocapture desktop::gnome::primary::tests::headless_mutter_accepts_the_planned_layouts
        rc=$?
        kill "$mutter_pid"; wait "$mutter_pid" 2>/dev/null
        [ $rc = 0 ] || tail -20 "$LOG"
        exit $rc'
