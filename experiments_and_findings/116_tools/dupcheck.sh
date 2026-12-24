#!/bin/bash
# Record 116: draw fast circles over Chrome on the tablet, take tablet screenshots while
# the pointer moves, and count how many pointer-sized blobs each one shows (2 = double pointer).
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
cd ~/.local/share/uscreen-research/116
spawn-at focus --id "$1" >/dev/null 2>&1 || true
sleep 0.6
adb -s R52X708AEHK exec-out screencap -p > dup-bg.png
T0=$(adb -s R52X708AEHK shell "date +%H:%M:%S")
python3 vmouse.py circles > dup-circles.log 2>&1 &
sleep 2
for i in 1 2 3 4 5 6; do adb -s R52X708AEHK exec-out screencap -p > dup-$i.png; done
wait
echo "since $T0"
python3 - <<'EOF'
from PIL import Image, ImageChops
bg = Image.open("dup-bg.png").convert("L")
cx, cy = int((2652 - 1920) * 2560 / 1464), int((538 - 81) * 1600 / 915)
R = int(300 * 1.75) + 80
box = (cx - R, cy - R, cx + R, cy + R)
b = bg.crop(box)
for i in range(1, 7):
    im = Image.open(f"dup-{i}.png").convert("L").crop(box)
    d = ImageChops.difference(im, b).point(lambda p: 255 if p > 40 else 0)
    w, h = d.size
    px = d.load()
    seen = set()
    blobs = []
    for y in range(0, h, 2):
        for x in range(0, w, 2):
            if px[x, y] and (x, y) not in seen:
                stack = [(x, y)]; seen.add((x, y)); n = 0; xs = []; ys = []
                while stack:
                    a, c = stack.pop(); n += 1; xs.append(a); ys.append(c)
                    for da, dc in ((2, 0), (-2, 0), (0, 2), (0, -2)):
                        q = (a + da, c + dc)
                        if 0 <= q[0] < w and 0 <= q[1] < h and q not in seen and px[q]:
                            seen.add(q); stack.append(q)
                if n >= 15:
                    blobs.append((n, min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys)))
    print(f"shot {i}: {len(blobs)} blobs", sorted(blobs, reverse=True)[:4])
EOF
