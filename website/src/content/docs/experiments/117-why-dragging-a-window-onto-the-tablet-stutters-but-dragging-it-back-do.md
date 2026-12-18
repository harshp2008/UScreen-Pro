---
title: "117 Why dragging a window onto the tablet stutters but dragging it back does not"
sidebar:
  order: 78
  label: "117 Why dragging a window onto the tablet stutters but dragg"
---

Date: 18 December 2026, 16:37 to 17:12 IST. Machine: Main laptop (HP Laptop 15-fd1xxx, board 8CAC,
BIOS F.26, Intel Core Ultra 7 155H, GNOME 46 Wayland, AC power, power profile Performance); tablet
SM-X616B on USB as DVI-I-1 2560x1600 at 90 Hz, scale 1.7486 (logical 1464x915 at 1920,81, right of the
1920x1080 laptop screen at scale 1). Code: `fix/r116-cursor-wiggle` (record 116 build, installed
16:25). No UScreen code or settings were changed in this record. GNOME Shell stayed PID 6613.

| Field | Value |
| :-- | :-- |
| **ID** | 117 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/117_tools/`; not published. |

## What was tested

### What the owner reported (18 Dec, 16:38 to 16:45 IST)

1. Dragging a window from the laptop to the tablet is "tragic": the tablet drops from 90 to about
   3 fps, then recovers to about 53, and the whole laptop lags while it happens.
2. Dragging from the tablet back to the laptop is smooth (90 to about 75 fps).
3. A window across both screens dropped the tablet to 3 to 10 fps, sometimes back to 50 to 90.
4. In Shell Shockers (a WebGL game in Chrome) on the tablet the game's own counter dipped 40, 35, 70.
5. He asked for the tablet's fps to be protected from other programs (a floor), except while the
   tablet is dimmed.

### Short answer

Two separate things add up.

1. **The scale switch (the one-way part).** GNOME gives a window the highest scale of any screen it
   touches. The laptop is at 1x and the tablet at 1.75x. The moment a window's edge touches the
   tablet, the app (Chrome here) is told to redraw at 1.75x, about 3 times the pixels, and GNOME
   re-imports its new, bigger buffers. For about 1 to 1.5 s the GNOME Shell main thread and the
   Chrome GPU process both sit near 100 % CPU, and the tablet gets about 11 frames per second.
   Going back, the switch to 1x happens only when the window has left the tablet completely, so the
   same hitch lands on the laptop screen, which the GPU drives directly; it shows as a small dip.
   Upstream report: GNOME mutter issue 1986, "GTK windows change scale too early when dragging between
   monitors" (https://gitlab.gnome.org/GNOME/mutter/-/issues/1986).
2. **Heat (the whole-laptop part).** The CPU package keeps hitting its thermal limit and slowing
   itself down. During his own drags the average CPU clock read 268 to 400 MHz, below the chip's
   400 MHz minimum (forced clock modulation), so every program slowed, not only the tablet. That
   makes his real drags much worse than mine.

A fps floor for the tablet is not possible in software: when the chip itself slows down, every
program slows with it, and priority does not help. Raising UScreen's priority (Nice 5 to 0,
CPUWeight 50 to 100) was dropped for that reason.


## Result

### Measurements



### Heat (cpu0 thermal_throttle, intel_pstate, RAPL)

- Since boot (about 15:27): `package_throttle_count` 10 409, total throttled time 95 984 ms, longest
  single event 1 606 ms (at 16:51). `core_throttle_count` 805.
- `fastlog.py` (every 0.2 s) on a 94 % idle desktop, 16:51:47 to 16:52:15: 117 throttle events,
  1.32 s throttled in 28 s; package temperature jumps 87 to 103 °C within 0.2 s, which a 1 s sampler
  misses.
- `samples-1642.csv` (every 1 s) average CPU clock 268 to 400 MHz at 16:42:18 to 16:42:27,
  16:42:58 to 16:43:06 (his laptop-to-tablet drags) and 16:44:41 to 16:44:51 (no drag; cause not
  known).
- Firmware power limits (intel-rapl-mmio): long term 35 W, short term 51 W. TCC offset 3 °C.
  `thermald` is running; it had set the Wi-Fi card's PCIe link to its lowest speed (2.5 GT/s), which
  is harmless.
- The fan sensor (`hp` hwmon fan1, fan2) reads 0 RPM with `pwm1_enable` 2 (automatic). HP consumer
  laptops often report a false 0 on Linux, so this is unverified. The owner can't hear the fan.

### Scripted moves (no pointer, `movetest.sh`), 16:59 to 17:03

The window was moved in 25 px steps every 0.1 s with spawn-at, laptop to tablet and back, twice on
Performance and twice on Balanced. (A first run at 16:56 to 16:59 is void: `--clamp` with
`--area unbounded` is rejected, so the window never moved.)

| Phase | grabs/s Performance | grabs/s Balanced |
|---|---|---|
| move laptop to tablet | 58.0, 65.2 | 50.1, 38.8 |
| held on tablet (game running) | 89.6, 89.5 | 89.3, 89.2 |
| move tablet to laptop | 45.6, 41.2 | 54.2, 67.5 |

No direction difference, no collapse, and no clear Performance and Balanced difference (throttled
3 to 32 ms per second in both). The profile was set back to Performance at 17:02:44.

### Real drags (`vdrag.py`, a virtual mouse doing Super + left drag), 17:04 to 17:06

| Phase | grabs/s | request to ready (ms) | convert (ms) |
|---|---|---|---|
| drag laptop to tablet, round 1 | 11.0 | 78.5 | 18.4 |
| drag laptop to tablet, round 2 | 10.9 | 81.6 | 13.9 |
| drag tablet to laptop, round 1 | 38.4 | 61.2 | 4.2 |
| drag tablet to laptop, round 2 | 46.1 | 21.7 | 6.0 |
| pointer only, either way | 10.4 to 11.2 (idle rate) | about 90 | 0.6 |

So the stutter needs a real window drag across the edge, and it is direction-dependent.

### Which part of the drag (`vdrag2.py`), 17:07 to 17:08

Each state held for 10 s: A, drag with the pointer on the laptop and the window mostly on the tablet;
B, drag with pointer and window on the tablet; D, drag held still on the tablet; C, the same moves by
script. All four ran at 81 to 89 grabs/s. Only the 1 s crossing before A showed 10.7 grabs/s again.
So neither "pointer on the tablet" nor "a drag" is the problem; the crossing is.

### The crossing at 20 samples a second (`fine.py` during `vdrag.py drag3`), 17:09:26 to 17:09:44

- Laptop to tablet: the window's right edge reaches the tablet at about 17:09:28.7 and its centre at
  29.6. From 28.6 to 29.9 the GNOME Shell main thread runs at 68 to 100 % CPU and the Chrome GPU
  process at 52 to 108 %, and the helper's output drops. It starts at the first touch, before the
  centre crosses.
- Tablet to laptop: the window fully leaves the tablet at about 17:09:41.8. From 41.9 to 42.9 the
  same spike happens (main thread 76 to 100 %, Chrome GPU 76 to 96 %), with the window wholly on the
  laptop.

The timing matches GNOME's rule of using the highest scale among the screens a window touches.

### Options

1. Leave it. The hitch is GNOME's design and lasts about a second, longer when the laptop is hot.
2. Run the tablet at scale 1 with a mode of the same logical size (about 1464x915). Windows stay at
   1x on both screens, so nothing redraws at the edge, and each tablet frame has about 3 times fewer
   pixels to copy, encode and render, which also means less heat. Cost: a softer picture on the
   tablet. Needs one display re-add (mind the 8 s replug guard) and a config backup. Waiting on the
   owner's yes.
3. 60 Hz on the tablet: less work and heat, but it does not remove the scale switch.
4. Cooling: a hard surface, clear vents or a stand. Physical, his to try.

### Tools (copies in `117_tools/`)

`sampler.py` (1 s: clocks, temperature, per-process CPU and GPU engine use), `fastlog.py` (0.2 s:
clock, temperature, throttle counters), `fine.py` (20 Hz: helper output, shell main thread, Chrome
GPU CPU), `movetest.sh` (scripted moves), `vdrag.py` and `vdrag2.py` (virtual-mouse drags, with the
owner's go-ahead for tests), `phases.py` (averages per phase), `timeline.py`. Raw files are in
`~/.local/share/uscreen-research/117/` on the Main laptop.

### What was not done

- No profiler: `perf_event_paranoid` is 4 and sysprof is not installed, so the GNOME side of the
  spike is timed, not traced.
- Energy readings (`energy_uj`) need root, so package power was not logged.
- The scale 1 test (option 2) and the 3 to 4 display test are still to do.

### How to undo

Nothing to undo: this record changed no code and no settings. The power profile was switched to
Balanced for the tests from about 17:01:03 to 17:02:44 (and briefly at 16:57:37 to 16:59:21, the void run) and set back to Performance.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/117_drag_lag_scale_switch_and_heat.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/117_drag_lag_scale_switch_and_heat.md)
