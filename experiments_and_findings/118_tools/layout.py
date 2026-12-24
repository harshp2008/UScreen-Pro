#!/usr/bin/env python3
"""Record 117: set laptop (eDP-1) and tablet (DVI-I-1) scales with Mutter's
temporary config (method 1, nothing written to ~/.config/monitors.xml).
Laptop at (0,0); tablet to its right at (laptop logical width, 81).
Usage: layout.py LAPTOP_SCALE TABLET_SCALE   e.g. 1 1.7486 (his normal)
       layout.py show
Prints the stage size (W H) for vdrag3.py."""
import sys
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
def call(method, args=None):
    return bus.call_sync("org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
                         "org.gnome.Mutter.DisplayConfig", method, args, None, 0, -1, None).unpack()

def state():
    serial, monitors, logical, props = call("GetCurrentState")
    cur = {}
    for (conn, *_), modes, mprops in monitors:
        for m in modes:
            if m[6].get("is-current"):
                cur[conn] = m
    return serial, logical, cur

def show():
    serial, logical, cur = state()
    W = H = 0
    for x, y, scale, tr, primary, mons, p in logical:
        c = mons[0][0]; m = cur[c]
        w, h = round(m[1] / scale), round(m[2] / scale)
        W, H = max(W, x + w), max(H, y + h)
        print(f"{c}: pos {x},{y} scale {scale:.4f} logical {w}x{h} mode {m[0]} primary {primary}")
    print(f"stage {W} {H}")

if sys.argv[1] == "show":
    show(); sys.exit(0)

want = {"eDP-1": float(sys.argv[1]), "DVI-I-1": float(sys.argv[2])}
serial, logical, cur = state()
def pick(c):
    s = [v for v in cur[c][5] if abs(v - want[c]) < 2e-3]
    if not s:
        sys.exit(f"{c}: scale {want[c]} not supported: {cur[c][5]}")
    return s[0]
ls, ts = pick("eDP-1"), pick("DVI-I-1")
lap_w = round(cur["eDP-1"][1] / ls)
prim = {mons[0][0]: primary for x, y, s, tr, primary, mons, p in logical}
tr = {mons[0][0]: t for x, y, s, t, primary, mons, p in logical}
out = [(0, 0, ls, tr["eDP-1"], prim["eDP-1"], [("eDP-1", cur["eDP-1"][0], {})]),
       (lap_w, 81, ts, tr["DVI-I-1"], prim["DVI-I-1"], [("DVI-I-1", cur["DVI-I-1"][0], {})])]
call("ApplyMonitorsConfig", GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, out, {})))
show()
