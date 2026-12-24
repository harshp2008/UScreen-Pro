import sys
from PIL import Image, ImageChops
for l in sys.argv[1:]:
    a = Image.open(f"shot-{l}-on.png").convert("RGB")
    b = Image.open(f"shot-{l}-off.png").convert("RGB")
    cx, cy = int((2652 - 1920) * 2560 / 1464), int((538 - 81) * 1600 / 915)
    box = (cx - 10, cy - 10, cx + 70, cy + 90)
    ca, cb = a.crop(box), b.crop(box)
    d = ImageChops.difference(ca, cb).convert("L")
    changed = [(i % 80, i // 80) for i, p in enumerate(d.getdata()) if p > 40]
    white = sum(1 for p in ca.getdata() if min(p) > 230)
    black = sum(1 for p in ca.getdata() if max(p) < 30)
    print(l, "changed", len(changed), "bbox",
          (min(x for x, _ in changed), min(y for _, y in changed), max(x for x, _ in changed), max(y for _, y in changed)) if changed else None,
          "white", white, "black", black)
    # ascii map of changed pixels, 2x2 cells
    grid = [[" "] * 40 for _ in range(50)]
    for x, y in changed:
        grid[y // 2][x // 2] = "#"
    print("\n".join("".join(r).rstrip() for r in grid if "".join(r).strip()))
