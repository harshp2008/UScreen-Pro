#!/usr/bin/env python3
"""Diff frames inside a window around the pointer, against the last frame before the Ctrl tap.
Usage: locate_window.py cx cy half base_index"""
import glob, sys
import numpy as np
from PIL import Image

cx, cy, half, base = (int(v) for v in sys.argv[1:5])
files = sorted(glob.glob("frames/*.png"))
def win(f):
    a = np.asarray(Image.open(f).convert("L"), dtype=np.int16)
    return a[cy-half:cy+half, cx-half:cx+half]
b = win(files[base])
for i in range(base + 1, min(base + 16, len(files))):
    d = np.abs(win(files[i]) - b) > 24
    n = int(d.sum())
    if n:
        ys, xs = np.nonzero(d)
        r = np.hypot(xs - half, ys - half)
        print(f"t={i/10:.1f}s changed={n:6d} radius min {r.min():5.0f} median {np.median(r):5.0f} max {r.max():5.0f}")
    else:
        print(f"t={i/10:.1f}s changed=     0")
