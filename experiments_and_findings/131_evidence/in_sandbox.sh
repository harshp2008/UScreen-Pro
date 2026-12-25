#!/usr/bin/env bash
# Runs a command with HOME, TMPDIR and the XDG folders in a throwaway folder, removed afterwards.
# Usage: in_sandbox.sh COMMAND [ARGS...]   (the folder is in $BOX)
set -u
BOX=$(mktemp -d /tmp/w11c-sandbox.XXXXXX) || exit 1
export BOX

cleanup() {
    # Never delete through a mount: look for one at or under the folder first. A private session's document portal
    # takes a moment to unmount after its bus has gone, so give it that.
    for _ in $(seq 50); do
        findmnt -rn -o TARGET | grep -qF -- "$BOX" || break
        sleep 0.2
    done
    if findmnt -rn -o TARGET | grep -qF -- "$BOX"; then
        echo "in_sandbox: something is mounted under $BOX, leaving it in place" >&2
        return
    fi
    case "$BOX" in
        /tmp/w11c-sandbox.*) rm -rf -- "$BOX" ;;
    esac
}
trap cleanup EXIT

mkdir -p "$BOX/home" "$BOX/tmp" "$BOX/run"
chmod 700 "$BOX/run"
env HOME="$BOX/home" TMPDIR="$BOX/tmp" XDG_RUNTIME_DIR="$BOX/run" \
    XDG_CONFIG_HOME="$BOX/home/.config" XDG_DATA_HOME="$BOX/home/.local/share" \
    XDG_CACHE_HOME="$BOX/home/.cache" "$@"
