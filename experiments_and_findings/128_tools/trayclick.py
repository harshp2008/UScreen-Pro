#!/usr/bin/env python3
"""Record 128: click an entry of UScreen's tray menu over D-Bus, the way the panel does (dbusmenu Event).
Usage: python3 -I trayclick.py "Make laptop the main screen"
"""
import sys

from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(dest, path, interface, method, args=None):
    return bus.call_sync(dest, path, interface, method, args, None, Gio.DBusCallFlags.NONE, 3000, None).unpack()


def items():
    """(bus name, object path) of every registered StatusNotifierItem."""
    registered = call(
        "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.freedesktop.DBus.Properties", "Get",
        GLib.Variant("(ss)", ("org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")),
    )[0]
    for entry in registered:
        # "name@/object/path" (GNOME's AppIndicator extension) or a bare bus name.
        name, _, path = entry.partition("@")
        yield name, path or "/StatusNotifierItem"


def find(node, label):
    ident, props, children = node
    if props.get("label") == label:
        return ident
    for child in children:
        found = find(child, label)
        if found is not None:
            return found
    return None


wanted = sys.argv[1]
for name, path in items():
    try:
        menu = call(name, path, "org.freedesktop.DBus.Properties", "Get",
                    GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "Menu")))[0]
        layout = call(name, menu, "com.canonical.dbusmenu", "GetLayout", GLib.Variant("(iias)", (0, -1, [])))[1]
    except GLib.Error:
        continue
    ident = find(layout, wanted)
    if ident is None:
        continue
    call(name, menu, "com.canonical.dbusmenu", "Event",
         GLib.Variant("(isvu)", (ident, "clicked", GLib.Variant("i", 0), 0)))
    print(f"clicked '{wanted}' (menu item {ident})")
    sys.exit(0)
print(f"no tray menu has an entry '{wanted}'", file=sys.stderr)
sys.exit(1)
