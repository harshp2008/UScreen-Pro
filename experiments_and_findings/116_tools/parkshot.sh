#!/bin/bash
# Record 116: park the test pointer over a window on the tablet, screenshot the
# tablet with and without the pointer, and count the pixels that changed around it.
# Usage: parkshot.sh <window-id> <label>
set -e
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland
cd ~/.local/share/uscreen-research/116
WIN=$1; LABEL=$2
spawn-at focus --id "$WIN" >/dev/null 2>&1 || true
sleep 0.5
python3 vmouse.py park 2652 538 4 > "park-$LABEL.log" 2>&1 &
sleep 2.5
adb -s R52X708AEHK exec-out screencap -p > "shot-$LABEL-on.png"
wait
sleep 0.6
adb -s R52X708AEHK exec-out screencap -p > "shot-$LABEL-off.png"
cat "park-$LABEL.log" | grep parked
python3 - "$LABEL" <<'EOF'
import sys
from PIL import Image, ImageChops
l = sys.argv[1]
a = Image.open(f"shot-{l}-on.png").convert("RGB")
b = Image.open(f"shot-{l}-off.png").convert("RGB")
cx, cy = int((2652 - 1920) * 2560 / 1464), int((538 - 81) * 1600 / 915)
box = (cx - 80, cy - 80, cx + 120, cy + 120)
d = ImageChops.difference(a.crop(box), b.crop(box)).convert("L")
changed = sum(1 for p in d.getdata() if p > 40)
whole = ImageChops.difference(a, b).convert("L")
far = sum(1 for p in whole.crop((0, 0, 800, 600)).getdata() if p > 40)
print(f"{l}: pixels changed near the pointer {changed}, in a far corner {far}")
EOF
