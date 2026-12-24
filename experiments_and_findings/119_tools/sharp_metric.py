#!/usr/bin/env python3
"""Record 119: compare the tablet screenshots of the still text window per sharpen mode.
Edge strength = mean absolute luma gradient; Laplacian variance = fine-detail energy;
overshoot = share of pixels pushed past the local 3x3 min/max of the off picture (halo check)."""
import numpy as np
from PIL import Image

D = "/home/harsh/.local/share/uscreen-research/117/sharpen_runs"
# window at logical (2140,150) 1000x700 on a 1472x920 tablet at (1920,81), shown on 2560x1600
sx, sy = 2560 / 1472, 1600 / 920
x0, y0 = int((2140 - 1920) * sx) + 40, int((150 - 81) * sy) + 160
x1, y1 = x0 + 1500, y0 + 900

def luma(m):
    a = np.asarray(Image.open(f"{D}/shot_{m}.png").convert("RGB"), dtype=np.float32) / 255.0
    a = a[y0:y1, x0:x1]
    return 0.299 * a[..., 0] + 0.587 * a[..., 1] + 0.114 * a[..., 2]

res = {}
for m in ("off", "bilinear", "sgsr"):
    y = luma(m)
    gx = np.abs(np.diff(y, axis=1)).mean()
    gy = np.abs(np.diff(y, axis=0)).mean()
    lap = (y[1:-1, 1:-1] * 4 - y[:-2, 1:-1] - y[2:, 1:-1] - y[1:-1, :-2] - y[1:-1, 2:])
    res[m] = y
    print(f"{m:9s} edge {(gx + gy) / 2 * 1000:.2f}  laplacian var {lap.var() * 1e4:.2f}  mean luma {y.mean():.3f}")

ref = res["off"]
pad = np.pad(ref, 1, mode="edge")
stack = np.stack([pad[i:i + ref.shape[0], j:j + ref.shape[1]] for i in range(3) for j in range(3)])
lo, hi = stack.min(0), stack.max(0)
for m in ("bilinear", "sgsr"):
    y = res[m]
    d = np.abs(y - ref)
    over = ((y > hi + 4 / 255) | (y < lo - 4 / 255)).mean() * 100
    print(f"{m:9s} vs off: mean diff {d.mean() * 255:.2f}/255, max {d.max() * 255:.0f}/255, overshoot {over:.2f}% of pixels")
Image.fromarray((np.clip(np.concatenate([res['off'][300:420, 0:500], res['sgsr'][300:420, 0:500]], axis=0), 0, 1) * 255).astype(np.uint8)).save(f"{D}/crop_off_vs_sgsr.png")
print("crop saved")
