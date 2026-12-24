#!/usr/bin/env python3
"""Monitor layout tool for the Super+P tests (record 128). GNOME Wayland only.

  mon.py state          one line per connected monitor: enabled or not, primary, position, mode, scale
  mon.py superp N       hold Super, press P N times, release (a virtual uinput keyboard)
  mon.py laptop         temporary layout: eDP-1 primary at 0,0, every other connected monitor to its right
  mon.py primary CONN   temporary layout: the current layout with CONN as primary

Layouts are applied with method 1 (temporary), so nothing is written to ~/.config/monitors.xml.
"""
import sys
import time

from gi.repository import Gio, GLib

BUS = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(method, params=None, reply=None):
    return BUS.call_sync(
        "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
        "org.gnome.Mutter.DisplayConfig", method, params,
        GLib.VariantType(reply) if reply else None, Gio.DBusCallFlags.NONE, 5000, None,
    )


def get_state():
    return call("GetCurrentState").unpack()


def monitors_of(state):
    """connector -> (current or preferred mode tuple, is-builtin)."""
    out = {}
    for (conn, vendor, _product, serial), modes, props in state[1]:
        cur = next((m for m in modes if m[6].get("is-current")), None)
        pref = next((m for m in modes if m[6].get("is-preferred")), modes[0])
        out[conn] = (cur or pref, bool(props.get("is-builtin")), vendor, serial)
    return out


def show():
    state = get_state()
    mons = monitors_of(state)
    logical = {m[0]: (x, y, s, p) for x, y, s, _t, p, ms, _pr in state[2] for m in ms}
    for conn, (mode, builtin, vendor, serial) in sorted(mons.items()):
        if conn in logical:
            x, y, s, p = logical[conn]
            where = f"enabled primary={'yes' if p else 'no '} pos={x},{y} mode={mode[0]} scale={s:g}"
        else:
            where = "DISABLED (connected, shows nothing)"
        print(f"{conn:7} {'builtin' if builtin else vendor:7} {serial:11} {where}")


def apply(layout):
    serial = get_state()[0]
    call("ApplyMonitorsConfig", GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, layout, {})))


def to_laptop():
    state = get_state()
    mons = monitors_of(state)
    scales = {m[0]: s for _x, _y, s, _t, _p, ms, _pr in state[2] for m in ms}
    order = sorted(mons, key=lambda c: (not mons[c][1], c))
    layout, x = [], 0
    for i, conn in enumerate(order):
        mode = mons[conn][0]
        scale = scales.get(conn, mode[4])
        layout.append((x, 0, float(scale), 0, i == 0, [(conn, mode[0], {})]))
        x += round(mode[1] / scale)
    apply(layout)


def make_primary(conn):
    state = get_state()
    mons = monitors_of(state)
    layout = [(x, y, s, t, ms[0][0] == conn, [(m[0], mons[m[0]][0][0], {}) for m in ms])
              for x, y, s, t, _p, ms, _pr in state[2]]
    apply(layout)


def super_p(count):
    from evdev import UInput, ecodes as e

    ui = UInput({e.EV_KEY: [e.KEY_LEFTMETA, e.KEY_P]}, name="record128-keys")
    time.sleep(1.0)  # the compositor needs a moment to pick up the new keyboard

    def key(code, down):
        ui.write(e.EV_KEY, code, down)
        ui.syn()
        time.sleep(0.15)

    key(e.KEY_LEFTMETA, 1)
    for _ in range(count):
        key(e.KEY_P, 1)
        key(e.KEY_P, 0)
        time.sleep(0.4)
    key(e.KEY_LEFTMETA, 0)
    time.sleep(0.5)
    ui.close()


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "state"
    if cmd == "state":
        show()
    elif cmd == "superp":
        super_p(int(sys.argv[2]))
    elif cmd == "laptop":
        to_laptop()
    elif cmd == "primary":
        make_primary(sys.argv[2])
    else:
        sys.exit(__doc__)
