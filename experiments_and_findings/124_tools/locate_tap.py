#!/usr/bin/env python3
"""Move the pointer to the middle of the tablet (right-most screen), wait, tap Left Ctrl once.
Prints the times of each step relative to the start of the script."""
import time
from evdev import UInput, ecodes as e

t0 = time.time()
cap = {e.EV_REL: [e.REL_X, e.REL_Y], e.EV_KEY: [e.KEY_LEFTCTRL, e.BTN_LEFT]}
ui = UInput(cap, name="UScreen research locate 123")
time.sleep(1.0)

def move(dx, dy, steps, pause):
    for _ in range(steps):
        ui.write(e.EV_REL, e.REL_X, dx); ui.write(e.EV_REL, e.REL_Y, dy); ui.syn(); time.sleep(pause)

move(200, 200, 40, 0.004)          # far bottom-right corner
move(-3, -3, 120, 0.01)            # back toward the middle, slowly
print(f"pointer placed at +{time.time()-t0:.2f}s", flush=True)
time.sleep(1.5)
ui.write(e.EV_KEY, e.KEY_LEFTCTRL, 1); ui.syn(); time.sleep(0.08)
ui.write(e.EV_KEY, e.KEY_LEFTCTRL, 0); ui.syn()
print(f"ctrl tapped at +{time.time()-t0:.2f}s", flush=True)
time.sleep(2.0)
ui.close()
