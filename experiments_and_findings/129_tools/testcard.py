#!/usr/bin/env python3
"""Record 129: a full-screen test card on one monitor, so nothing of the desktop is measured or recorded.

Usage: python3 -I testcard.py CONNECTOR MODEFILE
MODEFILE holds `static` (a plain card), `moving` (a window-sized block that travels across it at the screen's
refresh rate, like a window being dragged) or `quit`; it is read ten times a second.
"""
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402

connector, mode_path = sys.argv[1], sys.argv[2]
state = {"mode": "static", "t0": None, "x": 0.0}


def draw(_area, cr, width, height):
    cr.set_source_rgb(0.82, 0.82, 0.82)
    cr.paint()
    if state["mode"] != "moving":
        return
    w, h = width * 0.45, height * 0.55
    x, y = state["x"] % (width - w), height * 0.22
    cr.set_source_rgb(0.20, 0.22, 0.26)
    cr.rectangle(x, y, w, h)
    cr.fill()
    cr.set_source_rgb(0.95, 0.95, 0.95)
    for row in range(12):  # "text", so the block is not a flat colour to encode
        for col in range(18):
            cr.rectangle(x + 18 + col * (w - 36) / 18, y + 30 + row * (h - 50) / 12, 6 + (row * 7 + col * 5) % 17, 9)
    cr.fill()


def tick(area, clock):
    if state["mode"] == "moving":
        now = clock.get_frame_time() / 1e6
        state["t0"] = state["t0"] or now
        state["x"] = (now - state["t0"]) * 420  # pixels a second
        area.queue_draw()
    return True


def on_activate(app):
    window = Gtk.ApplicationWindow(application=app, title="UScreen test card")
    area = Gtk.DrawingArea()
    area.set_draw_func(draw)
    area.add_tick_callback(tick)
    window.set_child(area)
    monitors = window.get_display().get_monitors()
    target = next(
        (m for m in (monitors.get_item(i) for i in range(monitors.get_n_items())) if m.get_connector() == connector),
        None,
    )
    if target is None:
        print(f"no monitor {connector}", flush=True)
        app.quit()
        return
    window.fullscreen_on_monitor(target)
    window.present()

    def follow():
        try:
            with open(mode_path, encoding="ascii") as f:
                mode = f.read().strip()
        except OSError:
            mode = state["mode"]
        if mode == "quit":
            app.quit()
            return False
        if mode != state["mode"]:
            state["mode"], state["t0"] = mode, None
            area.queue_draw()
        return True

    def report():
        surface = window.get_surface()
        on = window.get_display().get_monitor_at_surface(surface).get_connector()
        print(f"card {window.get_width()}x{window.get_height()} on {on} fullscreen={window.is_fullscreen()}", flush=True)
        return False

    GLib.timeout_add(100, follow)
    GLib.timeout_add(1000, report)


app = Gtk.Application(application_id="app.uscreen.TestCard")
app.connect("activate", on_activate)
app.run([])
