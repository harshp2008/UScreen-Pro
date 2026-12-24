#!/usr/bin/env python3
"""Record 121: inject smooth wheel scroll (REL_WHEEL_HI_RES) from a temporary uinput mouse.
Usage: scroll_inject.py <laptop|tablet> <secs_each_way>
Moves the pointer into the middle of the chosen screen first, then scrolls down for N s and
up for N s, one event every 8 ms of -/+30 hi-res units (a quarter notch). Prints the event
count. The device is removed on exit."""
import sys, time
from evdev import UInput, ecodes as e

where, secs = sys.argv[1], float(sys.argv[2])
cap = {e.EV_REL: [e.REL_X, e.REL_Y, e.REL_WHEEL, e.REL_WHEEL_HI_RES], e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT]}
ui = UInput(cap, name="UScreen research wheel 121")
time.sleep(1.0)  # let libinput / mutter pick the device up

def move(dx, dy, steps=40, pause=0.004):
    for _ in range(steps):
        ui.write(e.EV_REL, e.REL_X, dx); ui.write(e.EV_REL, e.REL_Y, dy); ui.syn(); time.sleep(pause)

if where == "laptop":
    move(-200, -200)      # far top-left corner of the laptop panel
    move(4, 3, steps=120, pause=0.01)   # slow, so pointer acceleration stays near 1x
else:
    move(200, 200)        # far bottom-right corner (tablet is the right-most screen)
    move(-3, -3, steps=120, pause=0.01)
time.sleep(0.5)
n = 0
for sign in (-1, 1):
    end = time.time() + secs
    while time.time() < end:
        ui.write(e.EV_REL, e.REL_WHEEL_HI_RES, 30 * sign); ui.syn(); n += 1
        time.sleep(0.008)
ui.close()
print(f"{where}: {n} wheel events")
