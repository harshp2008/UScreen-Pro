#!/usr/bin/env python3
"""Record 116: press Super+Shift+Right once (GNOME: move the focused window to the next screen)."""
import time
from evdev import UInput, ecodes as e

keys = [e.KEY_LEFTMETA, e.KEY_LEFTSHIFT, e.KEY_RIGHT]
with UInput({e.EV_KEY: keys}, name="uscreen-r116-test-keys") as ui:
    time.sleep(1.0)
    for k in keys:
        ui.write(e.EV_KEY, k, 1); ui.syn(); time.sleep(0.03)
    for k in reversed(keys):
        ui.write(e.EV_KEY, k, 0); ui.syn(); time.sleep(0.03)
    time.sleep(0.3)
