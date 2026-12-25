#!/usr/bin/env python3
"""Record 134, part 3: in a throwaway headless GNOME Shell (own session bus, own runtime dir, own HOME), put two
windows on the second of two monitors (one normal, one maximized), remove that monitor, and report where the
windows end up; then bring the monitor back and report again. Run inside dbus-run-session."""
import json, os, subprocess, sys, time
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

SB = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(SB, "state.json")
env = dict(os.environ)
env.update(HOME=f"{SB}/home", XDG_CONFIG_HOME=f"{SB}/home/.config", XDG_DATA_HOME=f"{SB}/home/.local/share",
           XDG_CACHE_HOME=f"{SB}/home/.cache", XDG_RUNTIME_DIR=f"{SB}/run", GSETTINGS_BACKEND="keyfile",
           WINTEST_OUT=OUT, WAYLAND_DISPLAY="uscreen-wintest-0", GDK_BACKEND="wayland", GIO_USE_VOLUME_MONITOR="unix", GVFS_REMOTE_VOLUME_MONITOR_IGNORE="1", NO_AT_BRIDGE="1", GTK_A11Y="none")
for k in ("DISPLAY", "XDG_SESSION_TYPE", "GNOME_SETUP_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION", "GNOME_SHELL_SESSION_MODE"):
    env.pop(k, None)
second = sys.argv[1] if len(sys.argv) > 1 else "1472x920"
procs = []
log = open(os.path.join(SB, "shell.log"), "a")
zlog = open(os.path.join(SB, "zenity.log"), "a")
procs.append(subprocess.Popen(["gnome-shell", "--headless", "--wayland", "--no-x11", "--wayland-display", "uscreen-wintest-0",
                               "--mode=user", "--virtual-monitor", "1280x800", "--virtual-monitor", second], env=env, stdout=log, stderr=log))
bus = Gio.bus_get_sync(Gio.BusType.SESSION)

def dc(method, args=None, sig=None):
    return bus.call_sync("org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
                         "org.gnome.Mutter.DisplayConfig", method, args, None, Gio.DBusCallFlags.NONE, 5000, None).unpack()

def state():
    try:
        return json.load(open(OUT))
    except Exception:
        return None

def wait(cond, secs, what):
    end = time.time() + secs
    while time.time() < end:
        s = state()
        if s and cond(s):
            return s
        time.sleep(0.2)
    raise SystemExit(f"timed out: {what}; last state {state()}")

def report(tag, s):
    print(f"== {tag}: primary {s['primary']}, monitors {[(m['i'], m['x'], m['y'], m['w'], m['h']) for m in s['monitors']]}")
    for w in s["windows"]:
        mon = s["monitors"][w["monitor"]] if 0 <= w["monitor"] < len(s["monitors"]) else None
        inside = mon is not None and mon["x"] <= w["x"] and w["x"] + w["w"] <= mon["x"] + mon["w"] and mon["y"] <= w["y"] and w["y"] + w["h"] <= mon["y"] + mon["h"]
        print(f"   window {w['title']}: monitor {w['monitor']} rect ({w['x']},{w['y']} {w['w']}x{w['h']}) "
              f"maximized {w['maximized']} inside_its_monitor {inside}")

def apply(keep_second):
    serial, monitors, logical, _ = dc("GetCurrentState")
    cur = {}
    for (conn, _v, _p, _s), modes, _props in monitors:
        for m in modes:
            if m[6].get("is-current") or (conn not in cur and m[6].get("is-preferred")):
                cur[conn] = m[0]
        cur.setdefault(conn, modes[0][0])
    conns = [m[0][0] for m in monitors]
    lms = [(0, 0, 1.0, 0, True, [(conns[0], cur[conns[0]], {})])]
    if keep_second:
        lms.append((1280, 0, 1.0, 0, False, [(conns[1], cur[conns[1]], {})]))
    dc("ApplyMonitorsConfig", GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, lms, {})))
    return conns

try:
    for _ in range(150):
        try:
            dc("GetCurrentState")
            break
        except GLib.Error:
            time.sleep(0.2)
    s = wait(lambda s: len(s["monitors"]) == 2, 30, "two monitors")
    for title in ("A", "B"):
        procs.append(subprocess.Popen(["zenity", "--info", f"--title={title}", f"--text=window {title}"], env=env,
                                      stdout=zlog, stderr=zlog))
    s = wait(lambda s: len(s["windows"]) == 2 and all(w["monitor"] == 1 for w in s["windows"])
             and any(w["maximized"] for w in s["windows"]), 30, "windows on monitor 1")
    time.sleep(1)
    report("before: both windows on the second monitor", state())
    t0 = time.time()
    conns = apply(False)
    s = wait(lambda s: len(s["monitors"]) == 1, 10, "second monitor removed")
    time.sleep(1)
    print(f"   (second monitor {conns[1]} removed through DisplayConfig; {time.time() - t0:.2f} s until the shell saw one monitor)")
    report("after the second monitor is removed", state())
    apply(True)
    s = wait(lambda s: len(s["monitors"]) == 2, 10, "second monitor back")
    time.sleep(1)
    report("after the second monitor is back", state())
finally:
    for p in reversed(procs):
        p.terminate()
    for p in procs:
        try:
            p.wait(5)
        except subprocess.TimeoutExpired:
            p.kill()
