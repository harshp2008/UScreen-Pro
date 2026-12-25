#!/usr/bin/env bash
# Record 134, part 3: where do windows go when a second monitor is removed? Runs a throwaway headless GNOME Shell
# (own session bus, runtime dir, HOME and settings, two virtual monitors) in a sandbox under /tmp, so the live desktop,
# its layout and its settings are not touched. Prints the windows' monitor and rect before, after the removal and
# after the monitor comes back. Needs gnome-shell, zenity and python3-gi.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SB="$(mktemp -d /tmp/w11c-sandbox.XXXXXX)"
cleanup() {
    # Only remove what this script made, and never a mount point.
    if [[ "$SB" == /tmp/w11c-sandbox.* ]] && ! findmnt -rn --target "$SB" -o TARGET | grep -qx "$SB"; then
        rm -r -- "$SB"
    fi
}
trap cleanup EXIT
mkdir -p "$SB/home/.local/share/gnome-shell/extensions" "$SB/home/.config/glib-2.0/settings" "$SB/run"
chmod 700 "$SB/run"
cp -r "$HERE/wintest@uscreen.test" "$SB/home/.local/share/gnome-shell/extensions/"
cp "$HERE/drive.py" "$SB/drive.py"
cat > "$SB/home/.config/glib-2.0/settings/keyfile" <<'EOF'
[org/gnome/shell]
enabled-extensions=['wintest@uscreen.test']
disable-user-extensions=false
welcome-dialog-last-shown-version='99'

[org/gnome/desktop/interface]
enable-animations=false

[org/gnome/desktop/media-handling]
automount=false
automount-open=false
autorun-never=true
EOF
cd "$SB"
timeout 120 env -u XDG_CURRENT_DESKTOP -u XDG_SESSION_DESKTOP -u DESKTOP_SESSION -u DISPLAY \
    HOME="$SB/home" XDG_CONFIG_HOME="$SB/home/.config" XDG_DATA_HOME="$SB/home/.local/share" \
    XDG_CACHE_HOME="$SB/home/.cache" XDG_RUNTIME_DIR="$SB/run" GSETTINGS_BACKEND=keyfile \
    GIO_USE_VOLUME_MONITOR=unix GVFS_REMOTE_VOLUME_MONITOR_IGNORE=1 \
    dbus-run-session -- python3 -I drive.py 2>"$SB/stderr.txt" || { tail -5 "$SB/stderr.txt"; exit 1; }
