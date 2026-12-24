#!/usr/bin/env python3
"""Record 128: a full-screen window on one monitor that writes down the touch and pen events reaching it.

It covers that monitor, so input injected on the tablet lands here and nowhere else.
Usage: python3 -I inputpad.py CONNECTOR SECONDS LOGFILE
Each line: event type, the sending device's source, x, y, pressure (or -), button (or -).
"""
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GLib, Gtk  # noqa: E402

connector, seconds, path = sys.argv[1], int(sys.argv[2]), sys.argv[3]
log = open(path, "w", buffering=1)


def on_event(controller, _event):
    event = controller.get_current_event()  # the signal's own argument arrives as None in PyGObject
    if event is None:
        return False
    kind = event.get_event_type().value_nick
    device = event.get_device()
    source = device.get_source().value_nick if device else "-"
    tool = event.get_device_tool()
    if tool is not None:  # a graphics-tablet tool, which GDK can still report under the mouse device
        source = f"tool:{tool.get_tool_type().value_nick}"
    has_pos, x, y = event.get_position()
    has_p, pressure = event.get_axis(Gdk.AxisUse.PRESSURE)
    button = event.get_button() if kind.startswith("button") else "-"
    if has_pos:
        log.write(f"{kind} {source} {x:.0f} {y:.0f} {f'{pressure:.2f}' if has_p else '-'} {button}\n")
    return False


def on_activate(app):
    window = Gtk.ApplicationWindow(application=app, title="UScreen input test")
    label = Gtk.Label(label="UScreen input test: recording touch and pen for a few seconds")
    window.set_child(label)
    controller = Gtk.EventControllerLegacy()
    controller.connect("event", on_event)
    window.add_controller(controller)
    monitors = window.get_display().get_monitors()
    target = next(
        (m for m in (monitors.get_item(i) for i in range(monitors.get_n_items())) if m.get_connector() == connector),
        None,
    )
    if target is None:
        log.write(f"no monitor {connector}\n")
        app.quit()
        return
    window.fullscreen_on_monitor(target)
    window.present()

    def report():
        surface = window.get_surface()
        on = window.get_display().get_monitor_at_surface(surface).get_connector()
        log.write(f"window {window.get_width()}x{window.get_height()} on {on} fullscreen={window.is_fullscreen()}\n")
        return False

    GLib.timeout_add(1000, report)
    GLib.timeout_add_seconds(seconds, app.quit)


app = Gtk.Application(application_id="app.uscreen.InputTest")
app.connect("activate", on_activate)
app.run([])
