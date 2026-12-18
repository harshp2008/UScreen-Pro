#!/usr/bin/env python3
"""Record 117 test: real pointer drags of a window (Super + left drag, a mutter
grab), laptop->tablet and back, plus pointer-only moves across the boundary,
to see which part is direction-dependent. Usage: vdrag.py <label> <rounds>
Writes marks-<label>.txt in the same format movetest.sh uses."""
import os
import sys, time
from evdev import AbsInfo, UInput, ecodes as e

W, H = 3384, 1080
label, rounds = sys.argv[1], int(sys.argv[2])
marks = open(os.path.expanduser(f"~/.local/share/uscreen-research/117/marks-{label}.txt"), "w")
LAP, TAB = (480, 500), (2650, 540)
HZ, SECS = 125, 4.0

def mark(m):
    marks.write(time.strftime("%H:%M:%S") + f".{int(time.time()*1000)%1000:03d} {m}\n"); marks.flush()

ptr = UInput({e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT],
              e.EV_ABS: [(e.ABS_X, AbsInfo(0, 0, W - 1, 0, 0, 0)), (e.ABS_Y, AbsInfo(0, 0, H - 1, 0, 0, 0))]},
             name="r117-vdrag-pointer")
kbd = UInput({e.EV_KEY: [e.KEY_LEFTMETA]}, name="r117-vdrag-keys")
time.sleep(1.0)

def go(x, y):
    ptr.write(e.EV_ABS, e.ABS_X, int(x)); ptr.write(e.EV_ABS, e.ABS_Y, int(y)); ptr.syn()

def glide(a, b):
    n = int(HZ * SECS)
    for i in range(n + 1):
        go(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n)
        time.sleep(1 / HZ)

def drag(a, b):
    go(*a); time.sleep(0.3)
    kbd.write(e.EV_KEY, e.KEY_LEFTMETA, 1); kbd.syn(); time.sleep(0.05)
    ptr.write(e.EV_KEY, e.BTN_LEFT, 1); ptr.syn(); time.sleep(0.1)
    glide(a, b)
    ptr.write(e.EV_KEY, e.BTN_LEFT, 0); ptr.syn(); time.sleep(0.05)
    kbd.write(e.EV_KEY, e.KEY_LEFTMETA, 0); kbd.syn()

try:
    for r in range(1, rounds + 1):
        mark(f"r{r} ptrL2T start"); go(*LAP); time.sleep(0.2); glide(LAP, TAB); mark(f"r{r} ptrL2T end"); time.sleep(6)
        mark(f"r{r} ptrT2L start"); glide(TAB, LAP); mark(f"r{r} ptrT2L end"); time.sleep(6)
        mark(f"r{r} L2T start"); drag(LAP, TAB); mark(f"r{r} L2T end"); time.sleep(8)
        mark(f"r{r} T2L start"); drag(TAB, LAP); mark(f"r{r} T2L end"); time.sleep(8)
    mark("done")
finally:
    ptr.write(e.EV_KEY, e.BTN_LEFT, 0); ptr.syn()
    kbd.write(e.EV_KEY, e.KEY_LEFTMETA, 0); kbd.syn()
    go(1419, 1005)
    ptr.close(); kbd.close()
