---
title: "121 Does scrolling feel the same on the laptop and the tablet? (research, no change)"
sidebar:
  order: 82
  label: "121 Does scrolling feel the same on the laptop and the table"
---

Date: 2026-12-18, 18:36 to 18:45 IST. Branch `feat/tablet-sharpen` (record only, no code change).
Host: HP Laptop 15, Core Ultra 7 155H, Ubuntu 24.04, GNOME 46.2 Wayland, laptop panel eDP-1
1920x1080 at 60 Hz, scale 1. Tablet: Galaxy Tab S9 FE+ (SM-X616B), 2560x1600 at 90 Hz.
Mode under test: the 1472x920 trial from record 117 (tablet at scale 1, placed at 1920,81),
sharpen pass from record 119 on. `input_mode = "display"`, `touch_input = true`.

| Field | Value |
| :-- | :-- |
| **ID** | 121 |
| **Date** | 2026-12-18 (as written in the file) |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/121_tools/`; not published. |

## What was tested

The ask (18 Dec, 12:35 UTC): "Scrolling can feel different on different screens because of the
different scale sizes... So it looks everything feels the same size."

### Plain-words answer

Scroll **distance** already matches. One wheel notch or one finger-length of touchpad scroll moves
the page by the same number of logical pixels on both screens, and a logical pixel is now the same
physical size on both (0.180 mm on the laptop, 0.181 mm on the tablet). So a notch moves text the
same few millimetres on either screen.

What can still differ is **timing**: the tablet picture arrives about 25 ms later (p95 about 37 to
40 ms), and an occasional slow decode (max 53 to 65 ms) drops a frame. That reads as a scroll that
is the same length but a little "softer" or with a rare hitch. It is not a scale problem.

Example: scroll a long article one notch with the laptop touchpad. On the laptop the text jumps
by the app's step (say N logical px) and you see it on the next 60 Hz refresh. With the pointer over
the same article on the tablet, it jumps the same N px, which is the same length of glass because a
logical px is 0.18 mm on both, and you see it about 25 ms later.

### How each kind of scroll reaches the app

| Input | Path | Feel |
|---|---|---|
| Laptop touchpad or mouse, pointer over a tablet window | The real device, through libinput and Mutter. UScreen is not involved. | Identical to the laptop, including GNOME's kinetic scrolling. Only the picture is late. |
| Finger on the tablet, Display mode (current) | Tablet sends touch points; host injects a touchscreen mapped to the virtual output (`DVI-I-1`). | 1:1: the page follows the finger. The fling after release is the app's own (Chrome's), same as a laptop touchscreen. |
| Tablet as touchpad, native gestures on (default on GNOME/KDE Wayland) | Raw fingers to the `UScreen Touchpad` uinput clickpad (record 76). libinput produces `POINTER_SCROLL_FINGER`. | Same as a real touchpad, kinetic included. |
| Tablet as touchpad, native gestures off or not GNOME/KDE | Tablet gesture engine sends two-finger scroll; host writes `REL_WHEEL_HI_RES` (`scroll_by`, `host/src/input/uinput/device.rs`). | Wheel-style: no kinetic fling. This is the only path that feels different, and it is a fallback. |

Correction to my earlier note in this task: I first read the wheel path as the touchpad path. Record
76 shows the native clickpad is the default on GNOME Wayland, so the wheel path is only the fallback.


## Result

### Measurement

Tools in `121_tools/` (copied from `~/.local/share/uscreen-research/121/`):
`scroll_inject.py` (temporary uinput mouse, smooth wheel of 30 hi-res units every 8 ms, 4 s down
then 4 s up, about 990 events) and `run_scroll.sh` (opens a 6000-line zenity text window, places it
on each screen with spawn-at, samples UScreen's helper writes and gnome-shell main-thread CPU at
20 Hz, collects tablet decoder stats and host E2E). The window was closed afterwards.

| Run 18:42 | Helper writes/s (frames to daemon) | gnome-shell main CPU | Tablet frames per 5 s | Host E2E p50 / p95 |
|---|---|---|---|---|
| Text window on laptop, scrolling | 235 to 274 | 19 to 26% | 373, 381 (75 fps) | n/a |
| Text window on tablet, scrolling | 223 to 252 | 16 to 23% | 398, 391, 378 (76 to 80 fps) | 24.4 to 26.1 / 36.5 to 39.9 ms |

Tablet decode: avg 14.7 to 15.3 ms, p95 20.2 to 25.2 ms, max 53.3 to 65.2 ms.

What this shows: the stream held 76 to 80 fps while scrolling on the tablet, above the laptop
panel's 60 Hz. Scrolling did not lower the frame rate.

Limits (honest):
- The Shell Shockers Chrome window was still open on the tablet behind the test window and was
  already driving about 75 fps, so scroll load could not stand out from it. A quiet-screen run
  would show the scroll's own cost better.
- I did not confirm on screen that the injected wheel reached the text window (the pointer was
  moved to each screen's corner and back by relative motion). The numbers are frame-rate and
  delay numbers for the stream either way.
- Finger scroll on the tablet glass was not driven (that needs the tablet's touch path; injecting
  touches from adb is not the same as real fingers).

### What could make them feel the same (options, none built)

1. **Lower the delay** (records 17, 117): already the main lever. Each ms off E2E helps scroll most.
2. **Cut the slow-decode spikes** (max 53 to 65 ms): look at whether they line up with keyframes or
   big full-screen changes; a lower bitrate cap during big motion or a smaller GOP could help.
3. **Wheel fallback only**: turn two-finger scroll into a short kinetic fling on the host when
   native gestures are off. Only matters on X11, Cinnamon or wlroots.
4. **Scale check in the UI**: the 0.180 vs 0.181 mm match came from the 1472x920 trial. If he goes
   back to 175% on 2560x1600, a logical pixel is 0.181 mm too (2560/1.75 = 1463 px across the same
   glass), so scroll distance matches in both setups.

### Question for Harsh

Which scroll feels different to you: your finger on the tablet glass, or the laptop touchpad with
the pointer over a tablet window? The first is Chrome's own touch fling; the second is pure delay.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/121_scroll_feel_research.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/121_scroll_feel_research.md)
