---
title: "119 Sharpen the lower-resolution picture on the tablet (SGSR 1)"
sidebar:
  order: 80
  label: "119 Sharpen the lower-resolution picture on the tablet (SGSR"
---

Date: 18 December 2026, 18:06 to 18:34 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, GNOME 46.2 Wayland, AC power, power profile Performance); tablet SM-X616B (Galaxy Tab S9
FE+, Exynos 1380, Mali-G68 MP5, OpenGL ES 3.2, panel 2560x1600 at 90 Hz) on USB as DVI-I-1
(EVDI). Branch `feat/tablet-sharpen`, made from `fix/r116-cursor-wiggle` at 97288a2 (record 118).
Only the Android app changed; the host is the record 116 build.

| Field | Value |
| :-- | :-- |
| **ID** | 119 |
| **Date** | 2026-12-18 (as written in the file) |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/119_tools/`; not published. |

## What was tested

Follows record 118, which found that running the tablet at 1472x920 at scale 1 (the same size on
screen as 2560x1600 at 175 %) removes the drag stutter, at the cost of a softer picture.

### What the owner asked (18 Dec, 18:05 to 18:07 IST)

1. Switch to the 1472x920 mode so he can feel it. Done at 18:06 (backup
   `~/.local/share/uscreen-backups/2026-12-18-1806-before-1472-trial`). His words after trying it:
   "This is fluid, fluid, amazing, no lag."
2. "Work on the upskilling so we can get back our crisp quality": an upscaler in the Android app,
   so the computer can send fewer pixels and the tablet makes them look sharp again.
3. On a new branch, behind an on/off setting so he can compare, with the cost per frame and the
   delay measured on his tablet, installed with a backup for him to judge.

### Short answer

- **It works and keeps the frame rate.** The tablet now sharpens the 1472x920 picture on its GPU
  as it stretches it to 2560x1600, at the stream's own rate (75 to 90 fps here).
- **It adds about 3 ms of delay (estimate).** Host-measured delay from encode to the tablet stayed
  at 24 to 26 ms (27 ms with it off), but that measurement stops before the sharpen pass, which
  takes about 5 ms of wall time. So the true cost is about 5 ms on the tablet minus about 2 ms the
  measurement moved, roughly 3 ms.
- **The tablet's GPU goes from idle to about 67 % busy at its lowest clock (221 MHz).** With it off
  the display hardware does the stretch for free (GPU 0 %). That is some extra battery and heat;
  the tablet was on USB power.
- **Text edges are measurably sharper.** On a still text window, edge strength rose 13 % and fine
  detail energy 1.9x against the plain stretch. About 4.9 % of pixels overshoot their neighbours by
  more than 4/255, which can show as a thin halo around letters. Whether it looks better is his
  call, which is why it has a switch.
- **Settings > "Sharpen lower-resolution picture"** turns it on and off live (the decoder rebuilds
  in about 50 ms). It is on by default, and it only runs when the computer sends fewer pixels than
  the tablet has, so at full resolution nothing changes.

### Why SGSR 1

Options weighed (full research in the 18 Dec thread):

| Option | Cost on this tablet | Text quality | Decision |
|---|---|---|---|
| Plain stretch (what it did before) | free (display hardware) | soft | kept as the "off" path |
| Bilinear through the GPU | GPU 3.6 ms | same as plain | kept only as a test mode to measure the path's own cost |
| **Snapdragon Game Super Resolution 1 (SGSR 1)** | GPU 8.4 ms at 221 MHz | sharper edges, small halos | **chosen** |
| AMD FSR 1 (EASU + RCAS) | two passes, heavier | similar | not chosen: two passes and more GPU for a similar result |
| Machine-learning upscalers (e.g. Real-ESRGAN class) | far over the 11 ms frame budget on a Mali-G68 | best | ruled out for 90 Hz |

SGSR 1 is Qualcomm's single-pass, 12-tap, edge-directed upscaler with a clamped sharpen, made for
mobile GPUs, BSD-3-Clause licence (copy in `android/third_party/snapdragon-gsr/`). Its own README
warns that UI and text show its artifacts most; the halo figure above is that warning measured.

### How it works

1. The decoder writes into a `SurfaceTexture` (an external OES texture) instead of straight onto
   the screen.
2. Pass 1 copies that frame into an RGBA texture at the stream size (SGSR needs `textureGather`,
   which external textures don't support).
3. Pass 2 runs SGSR 1 from that texture onto an EGL window surface on the same `SurfaceView`, at
   the panel's full size, with vsync waiting off (`eglSwapInterval 0`) so it adds no extra frame.
4. The choice is made from the real picture size the decoder reports (its output crop), not from
   the screen-size hint the app gives the decoder. When the choice flips (resolution changes, the
   switch is pressed), the decoder is rebuilt once.
5. If the GL pass can't start on a device, it logs why, decodes straight to the screen as before,
   and stops trying for that run (no rebuild loop).

Files: `android/app/src/main/java/com/uscreen/video/SharpenRenderer.kt` (new),
`VideoReceiver.kt`, `Prefs.kt` (`sharpen_upscale`, default on), `ui/SettingsSheet.kt` (the
switch), `ui/ConnectionScreen.kt` and `MainActivity.kt` (wiring).

Test switch: `adb shell setprop debug.uscreen.sharpen off|sgsr|bilinear`; empty follows the
setting. It is read when the decoder is built.


## Result

### Measurements

Each mode: app relaunched with the test switch, 15 s to settle, then 40 s of logs (tablet logcat
tags UScreenSharpen and UScreenDecoder; host latency log). Stream 1472x920 at up to 90 fps, H.264,
hardware decoder `c2.exynos.h264.decoder` tier 1. Chrome (Shell Shockers) maximized on the tablet.

| Mode | fps shown | GL CPU per frame (avg) | GPU per frame (timer) | Host E2E p50 / p95 | Tablet decode+render p50 (host view) |
|---|---|---|---|---|---|
| off | 75 to 85 | none | none | 27.4 / 37.1 ms (8 windows, 26.1 to 28.5) | 16.3 ms |
| bilinear | 75 to 87 | 4.4 ms (3.5 to 5.2) | 3.6 ms | 24.4 / 34.0 ms (23.1 to 25.4) | 14.1 ms |
| sgsr | 74 to 90 | 4.9 ms (4.0 to 5.5) | 8.4 ms (8.1 to 8.6) | 24.9 / 32.9 ms (23.8 to 26.1) | 14.4 ms |

GPU load from Samsung's `/sys/kernel/gpu` (20 one-second samples per mode): off 0 % busy;
bilinear 23 % busy at 221 MHz; sgsr 67 % busy at 228 MHz average (the lowest step is 221 MHz,
highest 949 MHz). So the GPU has room to spare and doesn't need to clock up.

Picture check, still text window (zenity, 60 lines of mixed text) placed on the tablet, tablet
screenshots per mode, 1500x900 crop of the text:

| Mode | Edge strength (mean luma gradient x1000) | Fine detail (Laplacian variance x1e4) | Mean change vs off | Pixels overshooting off's 3x3 range by over 4/255 |
|---|---|---|---|---|
| off | 39.02 | 230.5 | - | - |
| bilinear | 38.77 | 227.4 | 3.7/255 | 0.26 % |
| sgsr | 44.07 | 438.3 | 6.9/255 | 4.86 % |

Not checked by eye by me; the owner judges the look.

Settings switch test (taps through `uiautomator`, 18:33): off at 18:33:49 (decoder rebuilt, sgsr
released, "sharpen off"), on at 18:33:58 (rebuilt, "Started sgsr 1472x920"). Both rebuilds took
about 50 ms. Settings was opened and closed with Back.

### Bugs found while building (all fixed)

1. Gradle 8.11 fails on the laptop's default JDK 25 (error text is only "192.0.2.10"). Build with
   `JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64`.
2. The first version decided from `formatWidth`/`formatHeight`, which is the tablet's screen size
   (2560x1600), not the stream, so it never turned on. Now it waits for the decoder's output crop.
3. The Mali compiler rejects a precision word inside a constructor (`coord + highp vec2(...)`),
   which the original SGSR source has. Changed to `vec2(...)`. The fallback worked as designed on
   that failure: plain picture, no loop.
4. The decoder pads the height to 928 (crop 920); the texture transform handles it.

### Limits and drawbacks

- Extra GPU work and some heat on the tablet; worth watching in long sessions on battery.
- The delay figure is an estimate (host latency can't see the GL pass); about 3 ms.
- Halos around high-contrast text, as SGSR's own README warns.
- Only the H.264 hardware path on this tablet was tested. Other tablets: the pass needs OpenGL ES
  3.1 (for `textureGather`); on older GPUs it falls back to the plain picture by itself.
- The host still logs "one copy per frame (size not a multiple of 64x16)" at 1472x920 because 920
  isn't a multiple of 16. Small, separate item.

### Undo

- Turn the switch off in Settings, or roll the app back:
  `adb -s <tablet serial> install -r ~/.local/share/uscreen-backups/2026-12-18-1819-apk-before-sharpen/uscreen-8169905-vc22.apk`
  (the app that was installed before, sha256 3553a6e3...; same signing key, so no uninstall).
- Back to 2560x1600 at 175 %: copy `config.toml` from
  `~/.local/share/uscreen-backups/2026-12-18-1720-before-scale-test/`, restart uscreen, set the
  tablet to 175 % in Settings > Displays.

### Tools

In `119_tools/`: `measure_sharpen.sh` (per-mode logs),
`gpu_sharpen.sh` (GPU busy and clock), `sharp_shot.sh` and `sharp_metric.py` (screenshots and the
picture numbers), `toggle_test.py` (the switch test), `patch_sharpen.py` and `patch_sharpen2.py`
(the code edits).


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/119_tablet_sharpen_pass.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/119_tablet_sharpen_pass.md)
