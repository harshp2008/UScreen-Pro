#!/usr/bin/env python3
"""Record 117 test 2: hold one state for 10 s each, so the helper's 5 s stats
describe it cleanly. A: drag with the pointer on the laptop and the window
mostly on the tablet. B: drag with pointer and window on the tablet. D: drag
held still with the pointer on the tablet. C: the same window moved by script
(no drag). Writes marks-drag2.txt."""
import math, os, subprocess, time
from evdev import AbsInfo, UInput, ecodes as e

W, H = 3384, 1080
marks = open(os.path.expanduser("~/.local/share/uscreen-research/117/marks-drag2.txt"), "w")
WID = "3861079156"
ENV = {**os.environ, "XDG_CURRENT_DESKTOP": "GNOME", "XDG_SESSION_TYPE": "wayland"}

def mark(m):
    marks.write(time.strftime("%H:%M:%S") + f".{int(time.time()*1000)%1000:03d} {m}\n"); marks.flush()

ptr = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT],
              e.EV_ABS: [(e.ABS_X, AbsInfo(0, 0, W - 1, 0, 0, 0)), (e.ABS_Y, AbsInfo(0, 0, H - 1, 0, 0, 0))]},
             name="r117-vdrag-pointer")
kbd = UInput({e.EV_KEY: [e.KEY_LEFTMETA]}, name="r117-vdrag-keys")
time.sleep(1.0)

def go(x, y):
    ptr.write(e.EV_ABS, e.ABS_X, int(x)); ptr.write(e.EV_ABS, e.ABS_Y, int(y)); ptr.syn()

def press():
    kbd.write(e.EV_KEY, e.KEY_LEFTMETA, 1); kbd.syn(); time.sleep(0.05)
    ptr.write(e.EV_KEY, e.BTN_LEFT, 1); ptr.syn(); time.sleep(0.1)

def release():
    ptr.write(e.EV_KEY, e.BTN_LEFT, 0); ptr.syn(); time.sleep(0.05)
    kbd.write(e.EV_KEY, e.KEY_LEFTMETA, 0); kbd.syn(); time.sleep(0.3)

def line(a, b, secs, hz=125):
    n = int(hz * secs)
    for i in range(n + 1):
        go(a + (b - a) * i / n, 500); time.sleep(1 / hz)

def wobble(lo, hi, secs, hz=125):
    t0 = time.monotonic()
    while (t := time.monotonic() - t0) < secs:
        go(lo + (hi - lo) * (0.5 - 0.5 * math.cos(2 * math.pi * 0.5 * t)), 500); time.sleep(1 / hz)

def place(x):
    subprocess.run(["spawn-at", "transform", "--id", WID, "--area", "unbounded", "--no-focus", "--no-wait",
                    "-p", str(x), "40"], env=ENV, capture_output=True)

try:
    place(0); time.sleep(3)
    # A: grab near the window's left edge; pointer stays on the laptop (x < 1920)
    go(20, 500); time.sleep(0.3); press(); line(20, 1500, 1.0)
    mark("A start"); wobble(1500, 1800, 10); mark("A end"); release(); time.sleep(5)
    # window left edge is now about 1780; grab its middle, which is on the tablet
    go(2260, 500); time.sleep(0.3); press()
    mark("B start"); wobble(2260, 2560, 10); mark("B end")
    mark("D start"); time.sleep(10); mark("D end"); release(); time.sleep(5)
    # C: same region, moved by script, no drag
    mark("C start")
    t0 = time.monotonic()
    while (t := time.monotonic() - t0) < 10:
        place(int(1480 + 300 * (0.5 - 0.5 * math.cos(2 * math.pi * 0.5 * t)))); time.sleep(0.02)
    mark("C end"); time.sleep(5)
    mark("done")
finally:
    release()
    place(0)
    go(1419, 1005)
    ptr.close(); kbd.close()
