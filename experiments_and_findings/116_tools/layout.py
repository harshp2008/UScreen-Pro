import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
r = bus.call_sync("org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
                  "org.gnome.Mutter.DisplayConfig", "GetCurrentState", None, None, 0, -1, None)
serial, monitors, logical, props = r.unpack()
modes = {}
for (conn, vendor, product, ser), ms, p in monitors:
    for m in ms:
        if m[6].get("is-current"):
            modes[conn] = m[0]
for x, y, scale, transform, primary, mons, p in logical:
    print(x, y, scale, primary, [m[0] for m in mons], [modes.get(m[0]) for m in mons])
