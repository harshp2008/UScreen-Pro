#!/usr/bin/env python3
"""Record 124 comparison: circle the pointer on the tablet (EVDI screen) for N seconds and
measure gnome-shell CPU, like the pointer phase of virtual_probe.py.
Usage: evdi_circle.py SECONDS"""
import math, os, subprocess, sys, time
from evdev import UInput, ecodes as e

secs = float(sys.argv[1])
HZ = os.sysconf("SC_CLK_TCK")
pid = int(subprocess.check_output(["pgrep", "-x", "gnome-shell"]).split()[0])
def ticks():
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])

ui = UInput({e.EV_REL: [e.REL_X, e.REL_Y], e.EV_KEY: [e.BTN_LEFT]}, name="UScreen research circle 123")
time.sleep(1.0)
def rel(dx, dy):
    ui.write(e.EV_REL, e.REL_X, int(dx)); ui.write(e.EV_REL, e.REL_Y, int(dy)); ui.syn()
for _ in range(40): rel(200, 200); time.sleep(0.004)     # bottom-right corner (tablet)
for _ in range(120): rel(-3, -3); time.sleep(0.01)       # toward its middle
time.sleep(1.0)
idle0, t = ticks(), time.monotonic()
time.sleep(secs)
idle_cpu = (ticks() - idle0) / HZ / (time.monotonic() - t) * 100
# a square path, 30 moves per side, one lap a second, so the pointer never drifts off the tablet
steps = [(4, 0)] * 30 + [(0, 4)] * 30 + [(-4, 0)] * 30 + [(0, -4)] * 30
k, c0, t0 = 0, ticks(), time.monotonic()
while time.monotonic() - t0 < secs:
    rel(*steps[k % len(steps)])
    k += 1
    time.sleep(1 / 120)
move_cpu = (ticks() - c0) / HZ / (time.monotonic() - t0) * 100
print(f"EVDI tablet: idle gnome-shell cpu {idle_cpu:.1f}%  pointer circling cpu {move_cpu:.1f}%  moves {k}")
ui.close()
