"""Synthetic mouse sweep, variable speed (experiment 107, round 3; copied into record 128 unchanged).

Usage: python3 -I sweep2.py SECONDS STEP_PX [HZ]
Pushes the pointer onto the tablet (right of the laptop screen), moves it in a square
loop of STEP_PX per event at HZ events/s (default 125), then brings it back.
"""
import sys, time
from evdev import UInput, ecodes as e

secs = float(sys.argv[1]) if len(sys.argv) > 1 else 10
step = int(sys.argv[2]) if len(sys.argv) > 2 else 4
hz = float(sys.argv[3]) if len(sys.argv) > 3 else 125
dt = 1.0 / hz
cap = {e.EV_REL: [e.REL_X, e.REL_Y], e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT]}
ui = UInput(cap, name="uscreen-128-sweep2")
time.sleep(1.5)

def move(dx, dy):
    ui.write(e.EV_REL, e.REL_X, dx)
    ui.write(e.EV_REL, e.REL_Y, dy)
    ui.syn()

for _ in range(60):
    move(100, 0); time.sleep(0.01)
for _ in range(20):
    move(-30, 10); time.sleep(0.01)
side = max(20, int(240 / max(step, 1)))
end = time.monotonic() + secs
n = 0
nxt = time.monotonic()
while time.monotonic() < end:
    for dx, dy in ((step, 0), (0, step), (-step, 0), (0, -step)):
        for _ in range(side):
            move(dx, dy); n += 1
            nxt += dt
            d = nxt - time.monotonic()
            if d > 0:
                time.sleep(d)
for _ in range(60):
    move(-100, 0); time.sleep(0.01)
ui.close()
print("moves sent", n, "step", step, "hz", hz)
