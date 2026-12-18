#!/usr/bin/env python3
"""Compare each frame with the frame before it and print how many pixels changed and where.
A Locate Pointer ripple shows as a ring of changed pixels around one point for about a second."""
import glob
import numpy as np
from PIL import Image

files = sorted(glob.glob("frames/*.png"))
prev = None
for i, f in enumerate(files):
    a = np.asarray(Image.open(f).convert("L"), dtype=np.int16)
    if prev is not None:
        d = np.abs(a - prev) > 24
        n = int(d.sum())
        if n:
            ys, xs = np.nonzero(d)
            box = f"x {xs.min()}-{xs.max()} y {ys.min()}-{ys.max()} size {xs.max()-xs.min()}x{ys.max()-ys.min()}"
        else:
            box = "-"
        print(f"t={i/10:.1f}s changed={n:7d} {box}")
    prev = a
print("frame size", prev.shape[::-1] if prev is not None else None)
