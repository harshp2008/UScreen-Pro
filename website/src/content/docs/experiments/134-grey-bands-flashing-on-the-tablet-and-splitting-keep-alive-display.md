---
title: "134 Grey bands flashing on the tablet, and splitting \"Keep alive display\""
sidebar:
  order: 92
  label: "134 Grey bands flashing on the tablet, and splitting \"Keep a"
---

**Date**: 2026-12-25, started 18:27 IST (end time at the bottom)
**Branch**: `fix/uscreen-keepalive-split` (from `fix/settings-persistence` at 021a840, the branch of draft PR #14, so the two do not conflict; `origin/main` was at 92d447f)
**Build**: commits a4efd56 to 6fc6e41, docs after
**Verdict**: PASS by test on the laptop: B1 fixed, keep-alive split built, windows shown to move off a removed screen in a headless GNOME Shell. Not run on the live tablet with this build, and the grey bands' mechanism inside the tablet is not reproduced.
**Status**: done in this run; live checks on a test build wait for Harsh (NEEDS_HARSH below)

| Field | Value |
| :-- | :-- |
| **ID** | 134 |
| **Date** | 2026-12-25 (as written in the file) |
| **Build** | `a4efd56`, `6fc6e41` (as written in the file) |
| **Verdict** | PASS by test on the laptop: B1 fixed, keep-alive split built, windows shown to move off a removed screen in a headless GNOME Shell. |
| **Raw results** | Kept in the repository under `experiments_and_findings/134_tools/`; not published. |

## What was tested

Unattended work-queue run `uscreen-keepalive-split`, attempt 1, on the main laptop with the
tablet attached. Part 0 is the flashing reported by Harsh at 15:41; parts 1 to 3 are the split of
"Keep alive display" and the windows left on a screen nobody can see.

### Machine, tablet and tools

| | |
| :-- | :-- |
| Laptop | main laptop, hostname `user` |
| CPU | Intel Core Ultra 7 155H, 16 cores, 22 threads |
| RAM | 22 GiB |
| GPU | Intel Arc Graphics (Meteor Lake-P), VA-API 1.20, iHD driver 24.1.0 |
| OS | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tablet | Samsung Galaxy Tab S9 FE+ (SM-X616B), Exynos 1380 (`s5e8835`), Android 16 (API 36), build BP4A.251205.006.DEVICE_SERIAL, panel 2560x1600 at 90 Hz |
| Live UScreen | daemon v8f63253 (1.3.0-alpha.1), tablet app 1.3.0-alpha.1+8f63253; not replaced in this run |
| Tools | rustc 1.98.1, cargo 1.98.1, ffmpeg 6.1.1-3ubuntu5 (libx264 164), adb 1.0.41, node 24.24.0, JDK 21 for Android builds |

### Part 0: the grey bands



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


## Result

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

### Parts 1 and 2: "Keep alive display" split in two



### What was there

`keep_alive` was one switch, "keep the monitor after the tablet leaves", and it could only mean
"until the tablet comes back". The app in the background was not seen by the host at all: with
`keep_connected_in_background` off (the default) the app closes its sockets when it leaves the
screen, but the tablet is still attached, so the virtual display stayed, with its windows, on a
screen nobody was looking at. Nothing in the host could tell "app closed" from "app showing".

### What it is now

Three keys, global with a per-tablet override like the others (`config.toml`, `[tablets.<serial>]`):

| Key | Default | Meaning |
| :-- | :-- | :-- |
| `keep_alive` | `false` | Keep the tablet's screen after it is unplugged (held at 1 fps, as before) |
| `keep_alive_minutes` | `0` | How long; 0 = until the tablet comes back (what `keep_alive = true` meant before) |
| `keep_display_in_background` | `true` | Keep it while the tablet is attached but the UScreen app is not on its screen; off removes it |

An old config means the same as before: `keep_alive = true` alone is "keep, no limit", and the
display stays while the app is in the background, as it did.

`host/src/daemon/presence.rs` decides, per tablet slot, from three inputs: the tablet attached or
not (adb), the slot's settings, and the app's input link. It hands the capture supervisor two
signals, `screen` (stream it) and `hold` (no one sees it, keep the monitor at 1 fps); neither means
the monitor is removed. The app's state comes from:

- a new `app_visibility` message the tablet app sends on start, on stop and after every connect
  (`TouchCapture.setAppVisible`, `MainActivity.onStart/onStop`); the display goes 2 s after the app
  says it left (`GRACE_TOLD`, so a glance at a notification does not re-plug a monitor);
- the input link closing without a word (an app older than this record, a crash): it counts after
  8 s (`GRACE_DROPPED`). The longer wait matters: an unplug closes the link about 3 s before adb
  reports the tablet gone, and in that window the unplug rule, not the background rule, must apply;
- a tablet whose app never opens its link counts as not showing 15 s after the attach (`GRACE_ATTACH`).

A display already removed stays removed if a longer keep-alive is chosen afterwards (no monitor
comes back for a tablet that is not there), and switching to Touchpad or Stylus mode removes a held
display, as before.

`keep_alive` left `EncoderSettings` and `CaptureConfig`: it is read live from the options registry,
so a change no longer needs Apply or a restart (removed from the desktop app's `HEAVY` list).

### Settings

- UScreen Pro, Settings > Modes > Extended Display, "Display and layout", and the same rows on each
  device page (screenshots `screenshots/134_keep_alive_global.png`, `screenshots/134_keep_alive_device.png`):
  "After the tablet is unplugged" (Remove / Keep for a while / Keep), "Keep it for" (1 to 120 min,
  shown only for Keep for a while), "Keep it while the app is in the background". One component
  (`KeepAliveRows.tsx`) serves both pages; on a device page the unplug choice overrides or resets
  both of its keys together.
- Tablet app, settings sheet, beside "Keep connected in background": "Keep this screen when you
  leave the app" (the background rule only: the unplug rule matters when the tablet is gone, so it
  is set on the computer). The tablet sets it as a device override, like its other settings.

Material 3 Expressive (item 14): the tablet row reuses the sheet's existing `SwitchRow`, a Material
3 `Switch` with the theme's colours, whose primary is the UScreen Pro green (`accentSoft`,
`#34D399` dark / `#047857` light), so no blue appears. No new component, shape or motion was added,
so the change neither adds nor removes an Expressive deviation; the sheet's own deviations are
record 133's (PR #18). The desktop app is not a Material app; its rows use its existing controls.

Undo and redo (item 15): choosing "Keep for a while" sets two keys in one change, which is one user
action, so it is one step of the desktop app's Saved/Undo toast; nothing automatic follows it.
No other undo was added or changed.

### Part 3: windows on a removed screen

Test: `134_tools/window_move_test/run.sh` starts a throwaway headless GNOME Shell 46 / Mutter 46.2
(own session bus, runtime dir, HOME and settings in a `/tmp/w11c-sandbox.*` folder; the live desktop
and its layout are not touched) with two virtual monitors, puts two windows on the second one (one
normal, one maximized) through a test-only extension that also reports positions, removes that
monitor through `DisplayConfig`, then brings it back. Result (`result_2026-12-25.txt`, run 3 times
with the same outcome):

| Step | Window A (normal) | Window B (maximized) |
| :-- | :-- | :-- |
| both on the second monitor | monitor 1, (1962,300) | monitor 1, (1472,0) |
| second monitor removed (seen by the shell 1.2 to 1.3 s after the request) | monitor 0, (490,300), inside it | monitor 0, (0,32), inside it |
| monitor back | stays on monitor 0 | stays on monitor 0 |

So on GNOME a removed screen's windows move to the laptop by themselves, keeping their place, and
do not jump back. Windows were stranded only while the screen was left in place with no one
looking at it: held after an unplug with no end, or kept while the app was in the background,
which the host could not see. Parts 1 and 2 remove the screen in both cases when the user asks for
it, and the windows then move. KDE, X11, COSMIC and Hyprland already switch the output off first
(`desktop::display::disable_output`) so their compositors move the windows. UScreen's virtual
display goes away when the helper exits (EVDI connector unplugged), which the test copies with a
layout change: both remove the logical monitor, which is what Mutter moves windows for. Not run
against EVDI itself, since that needs the live display.

Side effects of the test, for the record: the first two runs let D-Bus-activated services start
with the real HOME (evolution-calendar-factory, for seconds) and the nested shell's volume monitor
tried and failed to mount the tablet over MTP. The final `run.sh` gives the private bus the sandbox
HOME, uses the plain `user` session mode (no Ubuntu extensions), switches automount off and uses
only the local volume monitor. Every process it starts ends with it; none were left.

### Measurements

The changes are not in the per-frame path: `git diff` from part 0 to the end shows no change in
`host/evdi`, `capture/reader.rs`, `capture/encoder.rs`, `capture/packetizer*`, `capture/spawn.rs`
or `net/stream.rs`; the supervisor gained one `select!` branch, enabled only while no tablet is a
screen. So no fps change is expected.

Before (live daemon v8f63253, 1.3.0-alpha.1, libx264 1472x920@90, desktop mostly idle), 20:00:33
to 20:01:34, read from the daemon's journal, nothing on the desktop or tablet touched:
5420 frames encoded in 60 s (about 90 fps, max performance mode), 10.2 fresh captures a second,
capture-to-fifo p50 7.5 ms (median of 12 five-second windows), p95 at most 13.1 ms. Load average 6.5
falling to 4.0, `pgrep -c claude` 12, ffmpeg 80 % of a core, Chrome about 40 %, GNOME Shell 21 %;
QUIET set during the minute and cleared after. Numbers taken under load.

Screen-to-screen move: in the headless test the windows were on the remaining screen as soon as
the shell saw the monitor gone (1.2 to 1.3 s after the layout request, the time Mutter takes for
the change itself). UScreen adds 2 s (`GRACE_TOLD`) for the background rule and 3 s for the main
screen move (`main_screen::GRACE`, unchanged).

After: not measured on the live tablet. That needs this branch's daemon and app installed in place
of the live ones, which restarts the virtual screen (his rule: ask first). Listed under NEEDS_HARSH.

### Choices, and how to undo them

| Choice | Why | Undo |
| :-- | :-- | :-- |
| `keep_alive_minutes` with 0 = no limit, beside the old `keep_alive` | old configs keep their meaning with no migration | revert 0b63f45 and c009072 |
| Background rule defaults to keep | what the daemon did before; removing on every lock or app switch is a choice to make, not a surprise | set `keep_display_in_background = false` (or flip the default in `config/mod.rs`) |
| Graces 2 s (told), 8 s (silent close), 15 s (attach) | absorb a quick switch, the unplug-before-adb window and app launch | constants at the top of `daemon/presence.rs` |
| The app tells the host (`app_visibility`) rather than the host polling `dumpsys` | instant, no adb traffic; old apps still covered by the link-close rule | revert f5b1c18 (host keeps the link-close rule) |
| Tablet app shows only the background setting | the unplug setting matters when the tablet is gone | remove the row in `SettingsSheet.kt` |
| `keep_alive` no longer waits for Apply | it is read live now | put `"keep_alive"` back in `HEAVY` (`configMerge.ts`) |
| No UScreen code to move windows on GNOME | Mutter already does it (part 3 test); the bug was the screen not being removed | none needed |

### Running log



### Done

- Read the task, the git log, the open PRs (#14 settings persistence, #15 UX audit, #18 M3 audit) and records 130 and 131.
- Measured the bands in the coordinator's recording; found which slice each band is (part 0, above).
- Found in the journal why the stream has been x264 since 11:45 (B1) and fixed it with tests.
- Built the decoder probe and ran 8 configurations and 4 damaged controls on the tablet (no grey reproduced).
- Live baseline: 6 grey slices in 180 s.
- Parts 1 and 2: presence state machine, two new keys, `app_visibility` from the tablet app, settings in UScreen Pro and on the tablet (0b63f45, f5b1c18, c009072).
- Part 3: headless GNOME Shell test of where windows go (6fc6e41).
- Passive live baseline of fps and capture latency; QUIET cleared.
- Docs: README (unreleased note, version measured), CHANGELOG, docs/features.md, docs/backlog.md, the site's protocol page and this record's site page; `npm run build` of the site: check ok, 197 pages.
- Tests: host 327 passed, 0 failed, 4 ignored (305 before this run: +5 stand-in, +18 presence, +2 options, +1 protocol); desktop app (Tauri crate) 18 passed (+2); Android unit tests 75 passed, 0 failed (+2); `settings_parity.py` 0 differences; clippy and rustfmt clean; `npm run build` (tsc + vite) clean.

### To do

- After Harsh puts VA-API back (NEEDS_HARSH): count flashes again with the same 180 s recording.
- After Harsh installs this branch (NEEDS_HARSH): unplug with each of the three choices, background the app with the rule off, and take the "after" fps numbers the same way as the baseline.
- B2 (tier 0 retry), if wanted.

### Bugs found

| # | Bug | State |
| :-- | :-- | :-- |
| B1 | A failed VA-API test frame at daemon start (GNOME Shell had just crashed) made the daemon save `encoder = "libx264"` to the config for good | fixed (4ee1612) |
| B2 | The tablet's decoder stays at tier 1 (no low-latency hints) for the whole session after tier 0 refuses the 2560x1600@90 screen-size hint, even once the real 1472x920 stream is known. The probe configures tier 0 at 1472x920 without a refusal. Live decode p95 is about 180 ms at tier 1 | open |
| B3 | Single-frame grey band, exactly one x264 slice, on the tablet | started by B1; mechanism inside the tablet not reproduced |
| B4 | Decoder probe's ImageReader path crashes on the quiet stream (probe tool only) | open, tool only |
| B5 | The virtual display stayed while the tablet's app was in the background, so windows sat on a screen nobody saw; the host could not see the app leave | fixed (0b63f45, f5b1c18): `keep_display_in_background` |
| B6 | "Keep alive display" had no end: a screen held after an unplug kept its windows until the tablet came back | fixed (0b63f45): `keep_alive_minutes` |

### NEEDS_HARSH

1. Put the encoder back to `h264_vaapi` in UScreen Pro (it restarts the virtual screen), then count
   flashes with a 180 s `adb shell screenrecord` and `detect.py` as in part 0.
2. Install this branch's daemon and tablet app (the live ones are not replaced in this run; back up
   `~/.local/bin/uscreen` or the installed package first), then check: unplug with Remove, Keep for a
   while (1 min) and Keep; with "Keep it while the app is in the background" off, open another app on
   the tablet and watch the windows move to the laptop and the screen come back with the app; and
   take the "after" fps numbers.

**Ended**: 20:10 IST


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/134_tablet_flashes_and_keep_alive_split.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/134_tablet_flashes_and_keep_alive_split.md)
