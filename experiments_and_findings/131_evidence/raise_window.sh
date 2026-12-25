#!/usr/bin/env bash
# Does starting the desktop app a second time bring its window to the front? Runs a private headless GNOME Shell (its
# own session bus, home and runtime folder, a virtual 1280x800 monitor; the real session and screens are not touched),
# opens the app, covers it with another window, starts the app again and asks the shell which window has the focus.
#
# Usage: in_sandbox.sh dbus-run-session -- raise_window.sh /path/to/uscreen-pro-gui
set -u
GUI=$(realpath "$1") || exit 1
: "${BOX:?run this through in_sandbox.sh}"

# Nothing here may reach the real desktop or a real device.
unset DISPLAY WAYLAND_DISPLAY XDG_SESSION_ID
mkdir -p "$BOX/bin"
printf '#!/bin/sh\necho "List of devices attached"\n' >"$BOX/bin/adb"
chmod +x "$BOX/bin/adb"
export PATH="$BOX/bin:$PATH" XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland NO_AT_BRIDGE=1

PIDS=()
stop() {
    for pid in "${PIDS[@]}"; do kill "$pid" 2>/dev/null; done
    sleep 1
    for pid in "${PIDS[@]}"; do kill -9 "$pid" 2>/dev/null; done
}
trap stop EXIT

# A fresh profile would open GNOME's welcome dialog, which holds the keyboard focus.
gsettings set org.gnome.shell welcome-dialog-last-shown-version '999'

gnome-shell --headless --wayland --no-x11 --unsafe-mode --virtual-monitor 1280x800 \
    --wayland-display wq-raise >"$BOX/shell.log" 2>&1 &
PIDS+=($!)

eval_js() {
    gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell \
        --method org.gnome.Shell.Eval "$1" 2>/dev/null
}
state() {
    eval_js '"bottom to top: " + global.display.sort_windows_by_stacking(global.get_window_actors().map(a => a.meta_window)).map(w => w.title).join(", ") + " | focused: " + (global.display.focus_window ? global.display.focus_window.title : "nothing")' |
        sed -e "s/^(true, '\"//" -e "s/\"')\$//"
}
wait_for() { # wait_for TEXT: until the window list or focus mentions TEXT
    for _ in $(seq 100); do
        case "$(state)" in *"$1"*) return 0 ;; esac
        sleep 0.2
    done
    return 1
}

for _ in $(seq 150); do
    [ -S "$XDG_RUNTIME_DIR/wq-raise" ] && [ "$(eval_js '1')" = "(true, '1')" ] && break
    sleep 0.2
done
# The shell starts in the overview; leave it, as a desktop in use would be.
eval_js 'Main.overview.hide()' >/dev/null
sleep 1
export WAYLAND_DISPLAY=wq-raise GDK_BACKEND=wayland

"$GUI" >"$BOX/gui1.log" 2>&1 &
PIDS+=($!)
wait_for "focused: UScreen Pro" || { echo "the app never got the focus: $(state)"; cat "$BOX/gui1.log"; }
echo "app opened:        $(state)"
sleep 2

python3 -c '
import gi; gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
w = Gtk.Window(title="COVER"); w.set_default_size(1100, 750); w.show_all(); Gtk.main()' >"$BOX/cover.log" 2>&1 &
PIDS+=($!)
wait_for "focused: COVER" || echo "the cover window never got the focus"
echo "another app on top: $(state)"
sleep 2

start_again() {
    "$GUI" >"$BOX/gui2.log" 2>&1 &
    second=$!
    PIDS+=("$second")
    sleep 4
}
start_again
echo "app started again: $(state)"
if kill -0 "$second" 2>/dev/null; then echo "second process:    still running"; else echo "second process:    exited"; fi

# What bringing it forward does to where and how the window was.
app='global.get_window_actors().map(a => a.meta_window).find(w => w.title === "UScreen Pro")'
cover='global.get_window_actors().map(a => a.meta_window).find(w => w.title === "COVER")'
shape() {
    eval_js "(() => { const w = $app; const r = w.get_frame_rect(); return r.width + \"x\" + r.height + \" at \" + r.x + \",\" + r.y + (w.get_maximized() ? \" maximised\" : \"\") + (w.minimized ? \" minimised\" : \"\"); })()" |
        sed -e "s/^(true, '\"//" -e "s/\"')\$//"
}
for case in moved maximised minimised; do
    case "$case" in
        moved) eval_js "$app.move_frame(true, 200, 40)" >/dev/null ;;
        maximised) eval_js "$app.maximize(3)" >/dev/null ;;
        minimised) eval_js "$app.unmaximize(3); $app.minimize()" >/dev/null ;;
    esac
    sleep 1
    echo "$case, before:  $(shape)"
    eval_js "$cover.activate(global.get_current_time())" >/dev/null
    sleep 1
    start_again
    echo "$case, after:   $(shape) | $(state)"
done
