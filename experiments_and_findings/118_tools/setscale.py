#!/usr/bin/env python3
"""Record 117: set the tablet (DVI-I-1) scale with Mutter's temporary config.
Usage: setscale.py SCALE      (e.g. 1.0, 1.25, 1.748633861541748)
       setscale.py show
method 1 = temporary: nothing is written to ~/.config/monitors.xml.
The laptop (eDP-1) keeps its mode, scale and place."""
import sys
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
def call(method, args=None, sig=None):
    return bus.call_sync("org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
                         "org.gnome.Mutter.DisplayConfig", method, args,
                         GLib.VariantType(sig) if sig else None, 0, -1, None).unpack()

serial, monitors, logical, props = call("GetCurrentState")
cur_mode = {}
for (conn, *_), modes, mprops in monitors:
    for m in modes:
        if m[6].get("is-current"):
            cur_mode[conn] = m
for lm in logical:
    x, y, scale, tr, primary, mons, p = lm
    print("now:", [c[0] for c in mons], "pos", x, y, "scale", round(scale, 4),
          "mode", cur_mode.get(mons[0][0], [None])[0])
if sys.argv[1] == "show":
    sys.exit(0)

new_scale = float(sys.argv[1])
out = []
for lm in logical:
    x, y, scale, tr, primary, mons, p = lm
    conn = mons[0][0]
    if conn == "DVI-I-1":
        mode = cur_mode[conn]
        if not any(abs(s - new_scale) < 1e-3 for s in mode[5]):
            sys.exit(f"scale {new_scale} not supported; supported: {mode[5]}")
        new_scale = [s for s in mode[5] if abs(s - new_scale) < 1e-3][0]
        scale = new_scale
    out.append((x, y, scale, tr, primary, [(conn, cur_mode[conn][0], {})]))
args = GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, out, {}))
call("ApplyMonitorsConfig", args)
print("applied tablet scale", round(new_scale, 4))
