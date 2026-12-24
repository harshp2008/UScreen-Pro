#!/usr/bin/env python3
"""Record 116 test mouse: a virtual absolute pointer (uinput) that draws the
moves the tablet pointer tests need. Usage: vmouse.py <script> where script is
one of: probe, circles, scroll, hover, all. Logs a timestamped line per phase."""
import math
import subprocess
import sys
import time

from evdev import AbsInfo, UInput, ecodes as e

W, H = 3384, 1080          # whole desktop: laptop 1920x1080 at 0,0, tablet 1464x915 at 1920,81
TAB = (1920, 81, 1464, 915)
CX, CY = TAB[0] + TAB[2] // 2, TAB[1] + TAB[3] // 2

cap = {
    e.EV_KEY: [e.BTN_LEFT, e.BTN_RIGHT, e.BTN_MIDDLE],
    e.EV_ABS: [(e.ABS_X, AbsInfo(0, 0, W - 1, 0, 0, 0)), (e.ABS_Y, AbsInfo(0, 0, H - 1, 0, 0, 0))],
    e.EV_REL: [e.REL_WHEEL, e.REL_WHEEL_HI_RES],
}


def log(msg):
    print(time.strftime("%H:%M:%S") + f".{int(time.time()*1000)%1000:03d} {msg}", flush=True)


def go(ui, x, y):
    ui.write(e.EV_ABS, e.ABS_X, int(max(0, min(W - 1, x))))
    ui.write(e.EV_ABS, e.ABS_Y, int(max(0, min(H - 1, y))))
    ui.syn()


def pointer():
    env = {"XDG_CURRENT_DESKTOP": "ubuntu:GNOME", "XDG_SESSION_TYPE": "wayland"}
    import os
    env = {**os.environ, **env}
    return subprocess.run(["spawn-at", "query", "pointer"], capture_output=True, text=True, env=env).stdout.strip()


def circles(ui, secs, rev_per_s, r, hz=250):
    t0 = time.monotonic()
    n = 0
    while True:
        t = time.monotonic() - t0
        if t > secs:
            break
        a = 2 * math.pi * rev_per_s * t
        go(ui, CX + r * math.cos(a), CY + r * math.sin(a))
        n += 1
        time.sleep(1 / hz)
    return n


def scroll(ui, secs, hz=60, down=True):
    t0 = time.monotonic()
    while time.monotonic() - t0 < secs:
        ui.write(e.EV_REL, e.REL_WHEEL, -1 if down else 1)
        ui.write(e.EV_REL, e.REL_WHEEL_HI_RES, -120 if down else 120)
        ui.syn()
        time.sleep(1 / hz)


def main():
    what = sys.argv[1] if len(sys.argv) > 1 else "probe"
    with UInput(cap, name="uscreen-r116-test-mouse") as ui:
        time.sleep(1.0)  # let libinput/mutter pick the device up
        before = pointer()
        log(f"start {what}; pointer before {before}")
        if what == "park":
            x, y, secs = int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
            go(ui, x - 3, y)
            time.sleep(0.05)
            go(ui, x, y)
            log(f"parked at {x},{y} for {secs}s -> pointer {pointer()}")
            time.sleep(secs)
        if what == "probe":
            for x, y in [(CX, CY), (TAB[0] + 100, TAB[1] + 100), (960, 540)]:
                go(ui, x, y)
                time.sleep(0.4)
                log(f"sent {x},{y} -> pointer {pointer()}")
        if what in ("hover", "all"):
            log("hover: slow sweep over the tablet, 8 s")
            t0 = time.monotonic()
            while time.monotonic() - t0 < 8:
                t = time.monotonic() - t0
                go(ui, TAB[0] + 60 + (TAB[2] - 120) * (t / 8), CY + 200 * math.sin(t * 2))
                time.sleep(1 / 125)
            log(f"hover done -> pointer {pointer()}")
        if what in ("circles", "all"):
            log("circles: fast, 2 rev/s, r=300, 8 s")
            n = circles(ui, 8, 2.0, 300)
            log(f"fast circles done ({n} moves)")
            log("circles: slow, 0.5 rev/s, r=200, 6 s")
            n = circles(ui, 6, 0.5, 200)
            log(f"slow circles done ({n} moves)")
        if what in ("scroll", "all"):
            go(ui, CX, CY)
            log("scroll: down 4 s, up 4 s")
            scroll(ui, 4, down=True)
            scroll(ui, 4, down=False)
            log("scroll done")
            log("scroll + move: down 4 s while drawing circles")
            t0 = time.monotonic()
            while time.monotonic() - t0 < 4:
                t = time.monotonic() - t0
                a = 2 * math.pi * 1.0 * t
                go(ui, CX + 150 * math.cos(a), CY + 150 * math.sin(a))
                if int(t * 250) % 4 == 0:
                    ui.write(e.EV_REL, e.REL_WHEEL, -1)
                    ui.write(e.EV_REL, e.REL_WHEEL_HI_RES, -120)
                    ui.syn()
                time.sleep(1 / 250)
            log("scroll + move done")
        # put the pointer back on the laptop screen where it was
        try:
            bx, by = [int(v) for v in before.split(",")]
            go(ui, bx, by)
            time.sleep(0.3)
        except ValueError:
            pass
        log(f"end; pointer {pointer()}")


if __name__ == "__main__":
    main()
