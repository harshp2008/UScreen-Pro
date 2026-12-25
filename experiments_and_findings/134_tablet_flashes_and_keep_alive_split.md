# 134: Grey bands flashing on the tablet, and splitting "Keep alive display"

**Date**: 2026-12-25, started 18:27 IST (end time at the bottom)
**Branch**: `fix/uscreen-keepalive-split` (from `fix/settings-persistence` at 021a840, the branch of draft PR #14, so the two do not conflict; `origin/main` was at 92d447f)
**Status**: in progress

Unattended work-queue run `uscreen-keepalive-split`, attempt 1, on the main laptop with the
tablet attached. Part 0 is the flashing reported by Harsh at 15:41; parts 1 to 3 are the split of
"Keep alive display" and the windows left on a screen nobody can see.

## Machine, tablet and tools

| | |
| :-- | :-- |
| Laptop | main laptop, hostname `harsh` |
| CPU | Intel Core Ultra 7 155H, 16 cores, 22 threads |
| RAM | 22 GiB |
| GPU | Intel Arc Graphics (Meteor Lake-P), VA-API 1.20, iHD driver 24.1.0 |
| OS | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tablet | Samsung Galaxy Tab S9 FE+ (SM-X616B), Exynos 1380 (`s5e8835`), Android 16 (API 36), build BP4A.251205.006.X616BXXSGEZI3, panel 2560x1600 at 90 Hz |
| Live UScreen | daemon v8f63253 (1.3.0-alpha.1), tablet app 1.3.0-alpha.1+8f63253; not replaced in this run |
| Tools | rustc 1.98.1, cargo 1.98.1, ffmpeg 6.1.1-3ubuntu5 (libx264 164), adb 1.0.41, node 24.24.0, JDK 21 for Android builds |

## Part 0: the grey bands

### What the bands are

The coordinator's 30 s recording (`~/uscreen-flash-G2F0/rec.mp4`, kept local: it shows Harsh's
screen) was scanned frame by frame (`detect.py` in the scratch folder, the same logic as
`134_tools`). Three single-frame bands, all flat grey (luma about 130, no colour):

| Recorded frame | Rows in the 2560x1600 recording | Rows in the 1472x920 stream |
| :-- | :-- | :-- |
| 1342 | 0 to 108 | 0 to 63 |
| 1432 | 807 to 917 | 464 to 527 |
| 1972 | 0 to 108 | 0 to 63 |

The live encoder is `libx264 -preset ultrafast -tune zerolatency`. On this 22-thread laptop
x264's sliced threads cut a 1472x920 frame into 14 slices; `ffmpeg -bsf:v trace_headers` on a
test encode with the live arguments gives `first_mb_in_slice` = 0, 368, 736, ... (92 macroblocks
a row), so the slices start at macroblock rows 0, 4, 8, 12, 17, 21, 25, 29, 33, 37, 41, 46, 50, 54.
Slice 0 is rows 0 to 63 and slice 7 is rows 464 to 527: **each band is exactly one slice**.

### Why the stream is x264 at all (bug B1)

The journal shows the encoder was VA-API until 11:45, then:

```
11:45:54  Encoder h264_vaapi failed a test frame (No VA display found for device /dev/dri/renderD128.), trying once more
11:45:58  Encoder h264_vaapi does not work on this machine (...) — using libx264 instead.
11:45:58  Config written: encoder = "libx264" (was "h264_vaapi"), ...
11:45:58  Saved encoder = libx264 to the config
```

That start was the restart after the GNOME Shell crash of record 130. VA-API was not ready for a
few seconds, the daemon took two failed test frames as "does not work on this machine" and saved
libx264 into `config.toml`. At 19:00 the same one-frame VA-API test works again (`h264_vaapi`, one
slice per frame), but the config still says libx264, so every session since 11:45 has been 14-slice
software video at 90 fps, with ffmpeg at about 67 % of a core. The config change at 15:29 named in
the task is not in the journal as a `Config written` line; the 15:29 entries are the tablet
reconnecting (decoder tier 0 refused, tier 1 used).

### Where the grey comes from: tested, not reproduced outside the live app

A headless probe (`134_tools/decoder_probe`, its own package `com.uscreen.decoderprobe`,
installed beside the UScreen app, never in place of it) replays streams through the tablet's
`c2.exynos.h264.decoder`, configured like the app's tier 0 or tier 1, at 90 fps, and checks every
output frame's 14 slice bands for flat grey. It reads the frames through an `ImageReader` (CPU)
or through a `SurfaceTexture` and GL like the app's sharpen pass (`heavy=1` adds a full-size copy
and a 2560x1600 nine-tap pass, about the app's GPU load).

| Stream (live encoder arguments) | Decoder setup | Path | Frames checked | Grey slices |
| :-- | :-- | :-- | --: | --: |
| busy, 14 slices, 60 s | tier 1, 1472x920 | GL | 4640 | 0 |
| busy, 14 slices | tier 1, 2560x1600 hint (as the app) | GL | 4569 | 0 |
| busy, 14 slices | tier 1, 2560x1600 hint | ImageReader | 5361 | 0 |
| busy, 14 slices | tier 0, 1472x920 | GL | 4496 | 0 |
| busy, 14 slices | tier 1, 2560x1600 hint | GL heavy (x2) | 7311 | 0 |
| quiet (576 B frames, like live), 14 slices, 120 s | tier 1, 2560x1600 hint | GL heavy | 9179 | 0 |
| quiet, 14 slices, frames held 90 ms then sent at once every 2 s | tier 1, 2560x1600 hint | GL heavy | 8499 | 0 |

Controls (`mutate_au.py`): a slice removed from a frame, a slice cut in half, bits flipped in two
slices, and a whole P-frame removed. In none of them does this decoder show grey: a missing slice
is filled from the previous frame (dumped frames looked at by eye), a frame with flipped bits is
not output at all (1099 of 1100 frames out), a missing frame leaves no visible mark. ffmpeg's own
decoder finds 0 errors in all test streams.

So on its own the decoder does not make grey slices from these streams, whether the bitstream
is damaged or not, and the GPU read in the probe sees none in about 49,000 frames, where the live
tablet shows at least 2 a minute (6 in a 180 s recording at 18:35, which captured only about
10 fps). What the probe does not copy from the live app: drawing to a window surface that
SurfaceFlinger composes, the app being in the foreground, and arrival over the network. The exact
mechanism behind the grey is therefore **not proven**. What is proven is the chain that started it:
B1 made the stream multi-slice x264, and every band is one of those slices.

The ImageReader path of the probe crashes on the quiet stream (a native read from a released
image, at teardown and once mid-run): a fault in the probe, not in UScreen; the GL path is the one
that matches the app anyway.

### Live baseline

18:35:33 to 18:38:41, 180 s `adb shell screenrecord`, live daemon v8f63253, libx264 at
1472x920@90: **6 grey slices** (slices 0, 0, 7, 0, 7, 0), so at least 2.0 a minute. Load: load
average 8.4 rising to 11, `pgrep -c claude` 12, ffmpeg 67 % CPU, Chrome about 50 %; QUIET set.

### Fix

- **B1 fixed** (4ee1612): a failed test frame no longer writes `encoder` to the config. The working
  encoder stands in for this run only (`host/src/capture/encoders/stand_in.rs`), and the configured
  one is tried again, at most once a minute, whenever a virtual display is about to be created
  (a tablet connecting). Mid-session nothing switches, so going back never re-plugs a screen in use.
  5 unit tests cover: no stand-in, a fresh failure, coming back, failing again, another choice
  never overridden. Undo: revert 4ee1612.
- **Not changed: x264's slicing.** One slice per frame (`sliced-threads=0:threads=1`) was measured
  as the alternative: at 1472x920 it costs 0.8 ms a frame on a quiet desktop (same as 14 slices) and
  1.9 ms on busy content (1.2 ms with slices); at 2560x1600 busy content needs 16 ms, over the
  11 ms a 90 fps frame has (10 ms with slices). Load average 9 to 13 during those timings (other runs
  busy), so they are rough. Since the probe could not show that one slice prevents the grey, the
  encoder's threading was left alone rather than changed on a guess.
- **Harsh's laptop**: his config still says `libx264` (written by the old daemon). Putting VA-API
  back is one choice in UScreen Pro, but it restarts the virtual screen, and his standing rule is
  to ask before any display change, so it is listed under NEEDS_HARSH with the check to run after.

## Running log

### Done

- Read the task, the git log, the open PRs (#14 settings persistence, #15 UX audit, #18 M3 audit) and records 130 and 131.
- Measured the bands in the coordinator's recording; found which slice each band is (part 0, above).
- Found in the journal why the stream has been x264 since 11:45 (B1) and fixed it with tests.
- Built the decoder probe and ran 8 configurations and 4 damaged controls on the tablet (no grey reproduced).
- Live baseline: 6 grey slices in 180 s.

### To do

- Parts 1 to 3: keep-alive split, windows moved off a removed screen, settings UI.
- After Harsh puts VA-API back (NEEDS_HARSH): count flashes again with the same 180 s recording.

### Bugs found

| # | Bug | State |
| :-- | :-- | :-- |
| B1 | A failed VA-API test frame at daemon start (GNOME Shell had just crashed) made the daemon save `encoder = "libx264"` to the config for good | fixed (4ee1612) |
| B2 | The tablet's decoder stays at tier 1 (no low-latency hints) for the whole session after tier 0 refuses the 2560x1600@90 screen-size hint, even once the real 1472x920 stream is known. The probe configures tier 0 at 1472x920 without a refusal. Live decode p95 is about 180 ms at tier 1 | open |
| B3 | Single-frame grey band, exactly one x264 slice, on the tablet | started by B1; mechanism inside the tablet not reproduced |
| B4 | Decoder probe's ImageReader path crashes on the quiet stream (probe tool only) | open, tool only |
