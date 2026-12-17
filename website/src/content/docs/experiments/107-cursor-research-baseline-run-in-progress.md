---
title: "107 Cursor research, baseline run (in progress)"
sidebar:
  order: 68
  label: "107 Cursor research, baseline run (in progress)"
---

Date: 2026-12-17 (IST). Machine: Main laptop, Ubuntu 24.04, GNOME Shell 46.0 / mutter 46.2,
Wayland, fractional scaling on. Tablet: Samsung SM-X616B (DEVICE_SERIAL), USB 2.0, Android API 36.
`/etc/environment` still sets `MUTTER_DEBUG_DISABLE_HW_CURSORS=1` (software cursor, see RCA 56).
Branch: `exp/cursor-research` in a separate worktree at `f99fb67`. The owner's main checkout and
its uncommitted changes were not touched.

| Field | Value |
| :-- | :-- |
| **ID** | 107 |
| **Date** | 2026-12-17 (as written in the file) |
| **Build** | `f99fb67-dirty`, `f99fb67`, `aa6b0c9`, `8a14e40` (as written in the file) |
| **Verdict** | EVDI does deliver cursor position and shape events with hardware cursors on. |
| **Raw results** | not recorded |

## What was tested

Goal: measure the current setup (software cursor on) before any cursor change, so a later change
can be compared with exact numbers. The owner asked that nothing in UScreen change without this
research and testing, because earlier cursor fixes made the move from one screen to the other slow.

### Done

1. Built the host from the clean tree `f99fb67` (`cargo build --release`, 2 min 34 s) and the
   helper with gcc, both inside the worktree. Nothing copied to `~/.local/bin`.
2. 01:50:39 IST: started the test daemon from the worktree
   (`./target/release/uscreen --helper host/evdi/evdi_helper start`, PID 127975).

### Bug found: a clean test build disturbs the tablet app

What happened (MEASURED, daemon log `/tmp/uscreen-baseline-daemon.log`):

- The tablet app reports `f99fb67-dirty` (built from the owner's tree with uncommitted changes). The
  clean test host reports `f99fb67`. The host saw the mismatch and on its own ran
  `adb install -r ~/.local/share/uscreen/app-debug.apk` (the owner's own APK, dated 2026-11-24).
- After that install the tablet still reported `f99fb67-dirty`, so it is the same build the tablet
  already had. The host logged: "installed, but the device reports version 'f99fb67-dirty' while
  the host is 'f99fb67'".
- The test host never showed a picture: "Codec config not available after 5s" on every client
  connect, "EVDI output did not appear in kscreen-doctor within 3s", then the guard removed the
  virtual display ("the compositor stopped answering") and waited 60 s. The tablet showed
  "waiting for UScreen desktop" and the version mismatch. GNOME Shell kept running (same pid 6197).

Fix applied at 01:52 IST:

- Stopped the test daemon (SIGTERM to PID 127975; its helper exited with it).
- Started the owner's own installed build as a transient user unit:
  `systemd-run --user --unit=uscreen-restore --collect ~/.local/bin/uscreen --helper ~/.local/bin/evdi_helper start`.
  Its log: "APK check DEVICE_SERIAL: device f99fb67-dirty matches host f99fb67-dirty", virtual
  display created, streaming. Stop it with `systemctl --user stop uscreen-restore`.

Why the normal service does not start: `uscreen.service` has a drop-in whose `ExecStart` points at
`~/Documents/GITHUB PROJECTS/UScreen/target/release/uscreen`, and `target/release` is empty, so the
unit fails with 203/EXEC. Not changed.

Lesson for the rest of this research: test with a build whose version string matches the tablet
app (the owner's own tree or binary), or the version check reinstalls the app and the test is not
a fair baseline. Why the clean build got no picture is not known (GUESS: the codec config and the
display probe differ between the two trees; not checked).

### First baseline numbers (owner's build, software cursor on)

From the restored daemon's own latency lines, 01:53:14 and 01:53:19 IST, idle desktop, no mouse test:

| Measure | p50 | p95 |
| :-- | :-: | :-: |
| encode to display | 28.6 / 29.5 ms | 35.7 / 35.4 ms |
| tablet decode + render | 20.3 / 21.1 ms | 26.1 / 26.3 ms |
| TRUE end to end | 72.6 / 75.1 ms | 90.8 / 88.8 ms |
| request to ready (helper) | 14.9 / 15.4 ms | 204.8 / 198.3 ms |

Helper: about 21.8 grabs per second at that moment; ffmpeg 41 fps at that sample. Power profile was
`power-saver`, so Max Performance Mode was not applied.

### Owner's hands-on check (01:54 IST)

With his own build running and the software cursor on, the owner used the tablet: mouse movement
fine, no artifacts or cursor trails seen at that moment. He notes the trails may come back later
(earlier they built up over a long session). Not timed or recorded on video.

### Mouse sweep (owner's build, software cursor on)

Run on 2026-12-17 after the owner said yes ("you can do your script test now", 01:55 IST).
Binary `~/.local/bin/uscreen` version `f99fb67-dirty`, the same as the tablet app. Daemon was the
transient unit `uscreen-restore`. Config 2560x1600@60, `h264_vaapi`, stream scale 1. Power profile
`power-saver`. Tablet SM-X616B over USB. Raw output is in
`~/.local/share/uscreen-research/107/sweep-continuous-20261217.txt` and
`sweep-sparse-20261217.txt` on the laptop.

| Run | Time (IST) | Frames acked | encoder to screen p50 / p95 | capture-ready to screen p50 / p95 | host stages p50 / p95 |
| :-- | :-- | :-: | :-: | :-: | :-: |
| `doctor --latency --secs 10` (continuous) | 01:56:54 to 01:57:04 | 375 (98 with stage timing) | 28.9 / 36.3 ms | 75.9 / 92.5 ms | 49.4 / 69.5 ms |
| `doctor --latency --sparse --secs 10` (one step per 100 ms) | 01:57:13 to 01:57:23 | 372 (88 with stage timing) | 29.3 / 35.9 ms | 75.1 / 96.6 ms | 47.5 / 70.4 ms |

Both exited 0. The daemon stayed `active` after both runs, and its journal for those three minutes
had no error, warning, mismatch or install line.

What this shows:

- MEASURED: about 37 frames per second reached the tablet in both runs, against a configured 60.
- MEASURED: the host side (capture-ready to encoder out) is the larger share, about 48 ms of the
  about 75 ms total. Encoder to tablet screen is about 29 ms.
- MEASURED: continuous and sparse motion give nearly the same numbers.
- GUESS, not tested: some of the host time may be mutter drawing the software cursor into each
  frame, or the power-saver profile. Neither is checked yet. This is the baseline that a cursor
  change has to match or beat.

### Where the laptop-side time goes (read from the daemon log)

The daemon logs a stage breakdown every 5 s. Eight breakdowns fall in the sweep window (journal of
`uscreen-restore`, 01:56:50 to 01:57:30 IST, saved to
`~/.local/share/uscreen-research/107/daemon-log-during-sweep.txt` on the laptop). The stage names
are from `host/src/capture/latency.rs` (`DetailedTiming`): `host` is capture-ready to encoded packet.

| Stage | p50 range over the 8 windows | p95 range |
| :-- | :-: | :-: |
| req to ready (helper waits for EVDI to hand over a new picture) | 35.4 to 130.5 ms | 211.7 to 216.1 ms |
| grab | 0.3 ms | 0.4 to 0.5 ms |
| conv | 1.1 to 1.5 ms | 1.8 to 4.3 ms |
| fifo | 11.6 to 14.1 ms | 19.8 to 22.2 ms |
| encode | 47.9 to 48.6 ms | 50.6 to 53.3 ms |
| host total | 45.1 to 49.7 ms | 64.0 to 73.2 ms |

The helper also logged 8.4 to 11.0 grabs per second in the same window, and ffmpeg's own counter
read `fps= 39` and `speed=0.65x`.

What this shows:

- READ from the log: the encode stage alone is about 48 ms and almost constant. It is nearly all of
  the host time. Grabbing and converting the picture take under 2 ms.
- READ from the log: while the mouse swept, EVDI handed the helper only about 10 new desktop
  pictures per second. The 37 to 39 frames per second the tablet receives are mostly repeats.
  Part of each sweep is on the laptop screen, which does not change the tablet picture, so this
  is a lower bound for the tablet half (GUESS: maybe about 20 per second while the cursor is on
  the tablet; not measured separately).
- READ from `ps` at 02:00 IST: the running ffmpeg already uses the low-delay settings
  (`-fflags nobuffer -flags low_delay`, `-bf 0`, `-async_depth 1`, `-flush_packets 1`, `h264_vaapi`,
  `-rc_mode CQP -qp 24`, `-g 60`, input `rawvideo nv12 2560x1600 -framerate 60` from
  `capture.fifo`, output `-f avi pipe:1`). So B-frames and the VAAPI queue depth are not the cause
  of the 48 ms.
- GUESS, not tested: the 48 ms may be ffmpeg pacing the raw input at 60 fps behind the fifo, or
  the AVI muxer, or the power-saver profile. Not checked.
- What it means for the cursor fix: with the software cursor, the cursor on the tablet moves only
  when a new desktop picture arrives, about 10 times a second here, and each move waits about
  48 ms in the encoder. A cursor drawn by the tablet from the pointer position UScreen already
  receives would not wait for either. That supports option B (tablet-drawn cursor), but it is not
  tested yet.

### Owner's working version saved and pushed (02:05 to 02:10 IST)

Before any cursor code, the owner asked whether his working version was on GitHub. It was not:
`main` = `origin/main` = `f99fb67`, plus 13 uncommitted files (122 lines added, 23 removed, all
edited 2026-11-24 18:41 to 18:45 IST). The running host, helper and tablet app were built from
that tree (18:47 to 18:49 IST).

- Local copy: `~/.local/share/uscreen-backups/2026-12-17-working-version/` (the patch, the 13
  files as a tarball, the running `uscreen`, `evdi_helper` and `app-debug.apk`, `SHA256SUMS`).
- On his "Push it": a separate worktree `UScreen-wip-push-wt` from `f99fb67`, the patch applied,
  each file checked byte for byte against his checkout, committed as `aa6b0c9` on the new branch
  `wip/dynamic-pen-gnome-only-2026-11-24`, pushed to GitHub. `main` was not touched.
- After the push his checkout is unchanged: still on `main`, still 13 modified files, its diff
  hash equals the saved patch (`99b1cc80...`), and it has no difference from `aa6b0c9`.
- Undo: `git push origin --delete wip/dynamic-pen-gnome-only-2026-11-24`, then
  `git worktree remove ../UScreen-wip-push-wt` and `git branch -D wip/dynamic-pen-gnome-only-2026-11-24`.

### Plan for the tablet-drawn cursor, and the first check it needs

The idea: mutter goes back to its normal (hardware) cursor, so nothing paints the arrow into the
laptop's or the tablet's picture. EVDI hands the helper the cursor as events instead: the shape
(`cursor_set`: image, hot spot, shown or hidden) and the position (`cursor_move`: x, y). The host
sends those to the tablet, and the tablet draws the arrow on top of the video.

What is already in the code (READ, 02:10 IST, branch `wip/dynamic-pen-gnome-only-2026-11-24`):

- `host/evdi/helper_events.h` lines 230 to 245: `on_cursor_set` and `on_cursor_move` exist and
  only log `ON_CURSOR_SET ...` and `ON_CURSOR_MOVE pos=(x,y)` to stderr. Nothing forwards them.
- `host/evdi/evdi_helper.c` line 225: `evdi_enable_cursor_events` is on only with
  `USCREEN_CURSOR_EVENTS=1`. The helper inherits the host's environment
  (`host/src/capture/helper.rs` line 76 onward sets no `env_clear`).
- RCA 56 section 8.2 measured hardware cursors with events on: no cursor on the tablet. That is
  what is expected when nothing draws it. RCA 56 counted 0 `ON_CURSOR_*` events only under the
  software cursor (point 3). Whether EVDI delivers events under the hardware cursor was never
  counted. The comment at `evdi_helper.c` line 217 says it does not, but cites no count.

So the first check needs no code: with the hardware cursor on and `USCREEN_CURSOR_EVENTS=1`,
move the real mouse onto the tablet and count `ON_CURSOR_MOVE` lines. Events arriving means the
plan can work as described. None arriving means the position must come from somewhere else (for
example UScreen's own GNOME Shell extension, which already reports window focus). This needs the
flag out of `/etc/environment` and a reboot (RCA 56 section 8.1: a logout is not enough,
because the systemd user manager keeps the old environment). That is the owner's step.

### To do

- Done: `uscreen doctor --latency` sweep, continuous and sparse. Above.
- Done: stage breakdown read from the daemon log. Above.
- Find what the 48 ms encode stage actually measures and why it is so steady. Read the timing
  code first, then test only with the owner's build.
- Watch for the trails coming back over a long session, and note the time and uptime when they do.
- Boundary-crossing test: how long the cursor takes to cross, and whether it stutters.
- Then plan the hardware-cursor test (needs a log-out, the owner's step) and the prototypes.

### Bugs

- B1: a host whose version differs from the tablet app reinstalls the app on its own during a
  normal start. Above.
- B2: `uscreen.service` points at an empty `target/release` (203/EXEC). Above.

### Feasibility check: does EVDI send cursor events with hardware cursors on? (17 Dec 2026, 11:18–11:20 IST)

Setup:
- Harsh removed `MUTTER_DEBUG_DISABLE_HW_CURSORS=1` from /etc/environment (`sudo sed -i.bak-107 ...`, backup /etc/environment.bak-107) and rebooted. Boot 11:15:59 IST.
- Checked: 0 `MUTTER_DEBUG` entries in the gnome-shell (pid 6616) environment and in the systemd user manager environment. Mutter uses its hardware cursor.
- His own build (f99fb67-dirty, matches the tablet app, no reinstall) started as transient unit `uscreen-cursorcheck` with `USCREEN_CURSOR_EVENTS=1`:
  `systemd-run --user --unit=uscreen-cursorcheck --collect --setenv=USCREEN_CURSOR_EVENTS=1 ~/.local/bin/uscreen --helper ~/.local/bin/evdi_helper start`
- Harsh moved the mouse on the tablet screen for about 10 s (11:19:18–11:19:32).

Result (counted from the unit journal with `grep -c`):
- ON_CURSOR lines total: **469**. ON_CURSOR_MOVE: **448**. ON_CURSOR_SET: **21**.
- MOVE events per second while the mouse was on the tablet: 46, 58, 50, 60, 57, 48 (11:19:19–24), then 38, 41 (11:19:30–31). That is close to the 60 Hz refresh, compared with about 10 picture grabs a second.
- SET: `enabled=1 hot=(0,0) size=(64x64)` when the pointer enters the virtual screen, `enabled=0` when it leaves (last line 11:19:32.487).
- Coordinates are in virtual-screen pixels (seen x 92..1492, y 711..1396 on 2560x1600).

Verdict: **EVDI does deliver cursor position and shape events with hardware cursors on.** The invisible cursor in experiment 56 was nothing drawing those events, not missing events. The tablet-drawn cursor (option B) is possible on the EVDI side, and it could move about 5 times as often as the picture does today.

Not verified yet:
- whether trails show on the laptop screen (asked Harsh);
- whether hot spot (0,0) is right for every cursor shape (text beam, hand);
- the cursor image contents (the helper only logs size and hot spot).

State left running: `uscreen-cursorcheck` (his own build). The tablet shows no arrow in this mode until the tablet-drawn cursor exists.
Undo for the flag: `sudo cp /etc/environment.bak-107 /etc/environment`, then reboot.

### Tablet-drawn cursor: first build (17 Dec 2026, 11:25–11:38 IST)

Harsh saw no trails on the laptop during the feasibility check (11:53 IST message). He said to go ahead and build it, and that he will report within a week if trails come back.

Branch `feat/tablet-drawn-cursor`, commit `8a14e40`, built on `wip/dynamic-pen-gnome-only-2026-11-24` (`aa6b0c9`, his working version). Worktree: `~/Documents/GITHUB PROJECTS/UScreen-tabletcursor-wt`. Not pushed.

What changed (10 files, +731 / −8):
- **evdi_helper** (`host/evdi/helper_events.h`): forwards cursor events on stdout as one atomic line each.
  - `CURSOR_SET <enabled> <id> <w> <h> <hot_x> <hot_y> [<base64>]`. The id is an FNV-1a hash of the picture. The base64 ARGB8888 pixels are sent only the first time an id is seen.
  - `CURSOR_MOVE <x> <y> <mode_w> <mode_h>`.
  - Per-move stderr logging is replaced by a count in the 5 s stats line.
  - A picture that is not ARGB8888, is over 512 px, or has a bad stride is reported as hidden, not drawn.
- **daemon** (`host/src/net/cursor.rs`, new):
  - Keeps the latest shape and position per tablet slot in `watch` channels, so a slow link only ever sees the newest position.
  - The input WebSocket sends `cursor_shape` and `cursor` JSON. Pixels go once per connection per picture.
  - Moves travel on the input socket, never queued behind video frames.
  - The cursor is hidden when the helper stops.
- **app**:
  - `CursorOverlayView` is a transparent, non-clickable view stacked over the video SurfaceView in a FrameLayout. It returns false for touch and hover, so input capture on the SurfaceView is unchanged.
  - It draws the picture at the reported spot, scaled to the view.
  - It hides the arrow when the host hides it, when a picture can't be decoded, and when the socket drops.
  - `CursorPixels` converts DRM premultiplied little-endian pixels to straight-alpha ARGB.
- **Off by default:** without `USCREEN_CURSOR_EVENTS=1`, the helper prints no cursor lines and the app draws nothing.

Tests:
- Host: 7 new unit tests in `net::cursor`. Full suite: **225 passed, 0 failed, 2 ignored**.
- App: 4 new unit tests (`CursorPixelsTest`): **4 passed, 0 failed**.
- Not yet run on the tablet.

Test build (version `8a14e40-tc1`, kept out of `~/.local/bin`) in `~/.local/share/uscreen-research/107/build/`:

| File | sha256 (first 8) |
|---|---|
| `uscreen` | 07daca87 |
| `evdi_helper` | 34d43168 |
| `dist/app-debug.apk` | 44b950ba |

His live files are unchanged: `~/.local/bin/uscreen` 6bc9cfef, `~/.local/bin/evdi_helper` ed013fa8, `~/.local/share/uscreen/app-debug.apk` 38cf10ec.

How the test app gets on the tablet, and back:
- `find_apk` picks the newest APK among `~/.local/share/uscreen/app-debug.apk` and `dist/app-debug.apk` next to the running binary.
- The test host therefore installs the test app (`adb install -r`, same debug key, so the app's settings are kept).
- When his own build is restarted, the version mismatch makes it reinstall his 24 Nov app (bug B1 working as a rollback).

Build notes:
- `make build-helper` and `build-all.sh` copy into `~/.local/bin`, so they were not used.
- Gradle 8.11 fails under JDK 25 (error "192.0.2.10"); the build used `JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64`.

Test list (waits on Harsh's yes to put the test app on the tablet):
1. Arrow follows the mouse on the tablet; no ghost left on the laptop or tablet when crossing.
2. Shape changes: text beam, link hand, resize arrows.
3. An app or game with its own cursor picture: the tablet must draw that picture, not GNOME's arrow.
4. A game that hides the cursor and draws its own: the tablet must draw nothing (no double cursor).
5. Pointer lock / relative mouse: the cursor is hidden while locked.
6. A full-screen window on the tablet while the laptop keeps its top bar.
7. S Pen hover: check for a second dot from Android's own hover pointer.
8. Latency against the 107 baseline (75 ms capture-to-screen for the picture).

Not verified yet: everything on the tablet. It is also unknown whether mutter falls back to painting large or scaled cursors itself, which would put them in the video (no double cursor expected, because EVDI then reports the plane as hidden).


## Result

### Why the tablet-drawn cursor felt laggy, and the fixes (17 Dec 2026, 11:45 to 12:15 IST)

Harsh tested the first tablet-drawn cursor build (8a14e40-tc1) at 11:43 IST: "smooth, but laggy".
After the first fix he said it was still "slightly less responsive than my main laptop".
Branch `feat/tablet-drawn-cursor` in the worktree `UScreen-tabletcursor-wt`. Nothing pushed.
His own binaries (`~/.local/bin/uscreen` 6bc9cfef, `evdi_helper` ed013fa8) and APK (38cf10ec) were not touched.
Every test build ran as a transient `systemd-run --user` unit from `~/.local/share/uscreen-research/107/build-*`.

Moves were made with a virtual mouse (python evdev, `sweep.py`): a square of 4 px steps every 8 ms.
The laptop's helper reported about 56 to 60 cursor moves a second.

### Cause 1: Nagle on the input socket (fixed in 239c563)

- The video socket (8890) had TCP_NODELAY; the input socket (8891), which now carries the cursor moves, did not.
- Nagle holds a small message until the previous one is ACKed; adb delays ACKs.
- `ss -ti` on loopback before the fix: rtt 23.7 ms (var 11.9 ms); 686,974 bytes in 1,457 segments.
- After `set_nodelay(true)`: 138,273 bytes in 880 segments for 820 moves and 57 shape sets; each move goes out at once.
- Undo: revert 239c563.

### Cause 2: the cursor was drawn as part of the app window

- Tablet framestats (SM-X616B, 90 Hz, Skia OpenGL), last 120 frames, cursor drawn by `CursorOverlayView`:
  - frame start to screen: p50 33.3 ms, p90 44.3 ms;
  - gap between app frames: p50 33 ms, so about 30 redraws a second for 60 moves;
  - UI thread p50 5.4 ms; gfxinfo: 62% janky frames.
- Each move made the app redraw a full-screen window, and the screen saw at most about 30 of the 60 moves.

### Fix: a layer of its own (3ed23c4)

- `CursorLayer` (Android 13+) puts the pointer on a small `SurfaceControl` layer above the window
  (`rootSurfaceControl.buildReparentTransaction`, layer `Int.MAX_VALUE`).
- A move only changes the layer's position (`Transaction.setPosition`); the picture is drawn once per shape.
- SurfaceFlinger dump: `[BBQ] uscreen-cursor`, 64x64, composition DEVICE, so it is a hardware overlay plane
  and the app does not redraw at all.
- Older tablets keep `CursorOverlayView`.
- Measurement (tc3, tc4): position-only transactions come back with no present fence and latch -1
  (300 of 300 moves), so the time to screen can't be read directly.
  Move arrival to the compositor's completed callback (tc4, 3 windows of 250 to 301 moves):
  p50 13.0 ms, p90 17.9 to 18.3 ms, max 25.5 to 29.5 ms.
  The screen shows it at most one refresh (11 ms) after that.
- So the tablet's part fell from about 33 to 44 ms plus the wait for a redraw, to about 13 to 24 ms.

### Fix: prediction (3ed23c4, build tc5, ready, not yet on the tablet)

- `CursorPredictor` draws the pointer 16 ms (about one move) ahead of the last move, from a smoothed speed.
- No lead after a pause over 50 ms or a jump over 300 host px; the lead is capped at 48 host px.
- When no move comes for 34 ms, the pointer settles exactly where the computer has it.
- Off switch: `PREDICT = false` in `CursorLayer.kt`.
- 7 unit tests in `CursorPredictorTest`; all 59 Android unit tests pass.

### Builds

| Build | Version | What changed | uscreen | APK |
| --- | --- | --- | --- | --- |
| tc1 | 8a14e40-tc1 | tablet-drawn cursor in the app window | 07daca87 | 44b950ba |
| nodelay | 8a14e40-tc1 | + TCP_NODELAY on input | 065e667c | (tc1) |
| tc2 | 239c563-tc2 | + own layer | b7ec6533 | cf0d5294 |
| tc4 | 239c563-tc4 | + timing log | | |
| tc5 | 239c563-tc5 | + prediction | 272985b3 | 22e7d618 |

### Round 2: fast moves hopped, frame rate, fake frames, dock (17 Dec 2026, 12:25 to 13:15 IST)

Harsh tried the layer build (239c563-tc4) at 12:23 IST: "a lot more better", but in fast mouse circles
the tablet arrow "is jumping from one point to another" while the laptop's looks continuous. He also asked
about one generated ("fake") frame between real video frames, about the 38 to 41 fps he sees, and sent a
screenshot where a black box seems to clip into his dock.

### Why fast moves hopped

tc6 logs, `sweep.py 16`, 3 windows of 5 s (241, 301, 294 moves):

| | p10 | p50 | p90 | max |
| --- | --- | --- | --- | --- |
| gap between moves, on the laptop | 13.3 to 14.4 ms | 16.6 to 16.7 ms | 19.9 to 21.1 ms | 26 to 85 ms |
| gap between moves, on arrival at the tablet | 0.7 to 1.1 ms | 15.1 to 16.2 ms | 34.9 to 35.6 ms | 46 to 499 ms |

The laptop reports a move about every 16.7 ms (the virtual screen's 60 Hz), but the moves reach the tablet
in pairs, about every 33 ms. The tablet screen refreshes 90 times a second, so each position also stayed up
for one or two refreshes, unevenly. Both make a fast circle look like dots.

### Fix: place the cursor at every refresh (7f3f2ee, build tc6, on the tablet from 12:29 IST)

- The host stamps each cursor message with `t`, the time (microseconds) the helper reported the move.
- `CursorMotion` on the tablet maps those times to its own clock (the smallest arrival gap over the last
  120 moves), takes the speed from the newest 3 moves, and gives where the pointer will be when the frame
  shows (20 ms after the refresh starts).
- Limits: at most 40 ms or 64 host px past the newest move; no guess after a jump of 300 px or a pause of
  45 ms; the exact position once the pointer stops.
- `CursorLayer` places the layer from a Choreographer frame callback on one shared `cursor-vsync` thread.
- In the log, 451 refreshes in 5 s (90 a second), 345 to 347 of them moved the pointer.
- Off switch: `SMOOTH = false` in `CursorLayer.kt` (one placement per move, as tc4).
- Replaces `CursorPredictor` from 3ed23c4, which was never put on the tablet.
- Tests: 9 in `CursorMotionTest`; 61 Android unit tests and 10 host cursor tests pass; clippy clean.
- Not verified yet: Harsh's feel on tc6.

### Video frame rate: the copy into the GPU is the limit

Live (tc6, 13:00 IST): ffmpeg `h264_vaapi` at `speed=0.677x`, 41 fps, 201 to 203 encoded frames per 5 s,
ffmpeg 58% CPU, laptop-to-tablet about 75 to 78 ms (p95 87 to 91 ms).
The helper sends raw NV12 2560x1600 frames (about 6 MB each) through a fifo; ffmpeg copies each into a GPU
surface (`hwupload`) and encodes with `-async_depth 1`.

Offline tests, 180 grey frames piped in, no files written, with the live stream also running:

| Test | fps |
| --- | --- |
| pipe only, no upload | 167 |
| upload and download only, no encode | 38 |
| upload + h264_vaapi, async_depth 1 (as live) | 57 |
| upload + hevc_vaapi, async_depth 1 | 56 |
| upload + h264_vaapi, async_depth 4 | 74 |

- The pipe is not the problem; the copy of each full frame into the GPU is, and h264 vs hevc makes no
  difference.
- `async_depth` above 1 is faster but holds each frame in the encoder until the next one arrives, adding a
  frame of delay (comment in `capture/spawn.rs`), so it stays at 1.
- `-low_power 1` (the encoder's fast mode) has no entry point on this GPU for H.264 High
  (`vainfo`: EncSlice only); the 718 fps run for HEVC failed to open, so it means nothing.
- The real fix is to hand frames to the GPU without the copy (the helper writing into GPU memory, or
  uploading only the parts of the screen that changed). That is a larger change to the helper and is not
  started. Recorded as a to-do.

### Generated ("fake") frames: not done

- An in-between frame needs the next real frame before it can be made, so it adds at least one frame gap
  (about 25 ms at 40 fps) to the 75 ms there is now, plus the time to make it.
- Making it needs motion estimation on the tablet's GPU over a 2560x1600 picture every frame, and on a
  desktop (text, scrolling, windows sliding over each other) it smears and ghosts.
- It would not make the cursor faster: the cursor is drawn by the tablet at every refresh, apart from the
  video, since tc6.
- So: not built. Raising the real frame rate (above) helps more.

### Dock screenshot: not a UScreen bug

- Pixel values in his screenshot: the black box is (17,17,17); the part under the dock is (18,18,18); the dock
  over the wallpaper is about (44,40,53) where the wallpaper is about (140,122,190).
- That fits a dock about 79 to 85% opaque in near-black: Dash to Dock `background-opacity` is 0.85,
  `transparency-mode` DYNAMIC.
- So the dock is drawn on top, and the black window behind it shows through faintly. Same on the laptop
  screen. Nothing to fix in UScreen.

### Incident: terminal stopped answering (12:35 to 13:11 IST)

- An offline test wrote 300 raw frames (about 1.8 GB) to `/tmp` and then encoded them twice; from then on
  every gateway call from that task timed out, even `echo`.
- The coordinator deleted the file at 12:52; Harsh restarted `open-terminal.service` and `mcp-gateway.service`
  at 13:11. Later tests were piped, 180 frames, each under `timeout 40`.

### Builds (round 2)

| Build | Version | What changed | uscreen | APK |
| --- | --- | --- | --- | --- |
| tc5 | 239c563-tc5 | prediction per move (never on the tablet) | 272985b3 | 22e7d618 |
| tc6 | 239c563-tc6 | per-refresh placement, host timing | e21fa1fc | 6b7dc00c |

### Still to do

- Harsh's feel on tc6.
- The test cases: an app with its own cursor picture, a game that hides the cursor, pointer lock,
  full screen on the tablet, S Pen hover, shape changes, crossing between screens.
- Frames into the GPU without the copy (helper change), for a real 60 fps.
- The whole laptop-to-tablet cursor delay, end to end.

### Round 3: why the cursor still hopped, and the fix (17 Dec 2026, 13:20–13:46 IST)

Harsh (07:50 UTC): "It is smoother, I guess, but still... It doesn't feel great... it says 38 FPS and doesn't feel like 90 hertz."

### Check on the combined build (uscreen-sync108, app 1702921-us1)

- **The arrow is the tablet's own layer, not the video.** SurfaceFlinger lists `uscreen-cursor` at z=2147483647 above the video SurfaceView, and the helper reports "cursor left out of the stream".
- **Clippy on the combined build:** `cargo clippy --all-targets` gives no warnings. The `div_ceil` fix at `cursor.rs:150` was already merged.
- **The 10 moves a second seen at 13:20 was his own slow, stop-start mouse use.** The tablet's "gap on the computer" figure counts the pauses too. A steady sweep gives 59–60 moves a second at every speed.

Synthetic sweep (`sweep2.py`: STEP px per mouse event at 125 Hz, square loop, 11 s), numbers per 5 s window while moving:

| Build | Speed | Computer gap p50 | Arrival gap p10 / p50 / p90 | Refreshes | Pointer moved | Stood still while moving |
| --- | --- | --- | --- | --- | --- | --- |
| us1 (round 2) | 1 px | 16.7 ms | 0.6 / 16.8 / 36.0 ms | 451 | 305 | not counted |
| us1 | 4 px | 16.7 ms | 0.6 / 16.0 / 35.3 ms | 452 | 339 | not counted |
| us1 | 12 px | 16.7 ms | 0.6 / 15.2 / 34.4 ms | 448 | 219 | not counted |
| tc7 | 1 px | 16.7 ms | 0.7 / 16.1 / 35.2 ms | 452 | 438 | 14 |
| tc7 | 4 px | 16.7 ms | 0.6 / 16.0 / 35.3 ms | 451 | 434 | 17 |
| tc7 | 12 px | 16.6 ms | 0.8 / 15.6 / 35.3 ms | 452 | 345 | 107 |
| **tc8** | 1 px | 16.7 ms | 0.8 / 16.5 / 35.1 ms | 452 | **438** | 14 |
| **tc8** | 4 px | 16.7 ms | 0.7 / 15.7 / 35.0 ms | 452 | **444** | 8 |
| **tc8** | 12 px | 16.7 ms | 0.7 / 15.7 / 34.3 ms | 452 | **434** | 18 |

### What was wrong

- The computer sends the pointer evenly, 60 times a second. The tablet refreshes 90 times a second and places the layer at every refresh.
- **The moves reach the tablet in pairs:** two together, then nothing for about 33 ms (arrival gap p10 0.6 ms, p90 36 ms). Compared with the fastest move, a move is late by p50 11–16 ms, p90 27–31 ms, max about 43 ms.
- Round 2 drew the pointer ahead of the newest move, capped at 40 ms and 64 px. Waiting for the next pair ran past the cap, so **the pointer stood still on about a third of refreshes and then jumped.** At fast speed it was half. That is the "jumping from one point to another" he described, and why it didn't feel like 90 Hz.
- **Where the pairs come from:** the adb USB link that carries the input socket (`adb reverse`, UsbFfs). The computer side sends each move the moment it has it (one WebSocket message per move, Nagle off). adb's faster mode (`delayed_ack`) would remove the wait between packets, but the tablet's adb does not offer it. Tried Debian adb 34.0.4 and SDK adb 37.0.1 with `ADB_BURST_MODE=1`: neither listed it. The normal adb server was put back.

### The fix (branch `feat/tablet-drawn-cursor`, not pushed)

- **`ae1d56b`:** `CursorMotion` keeps the last 8 moves and draws the pointer where the computer's pointer was when the frame reaches the screen, less a small wait. The wait covers most late moves (adapts, at most 40 ms), so most refreshes fall between two moves that have both arrived and the pointer is drawn between them. Past the newest move it carries on at its speed for at most 30 ms. The 5 s log now shows how late moves were, the wait, and refreshes where the pointer stood still.
- **`d7bc055`:** distance cap 64 → 128 px (the fast case parked at the cap), wait covers 90% of late moves, and a guess past the newest move eases back to it over 30 ms when moves stop instead of jumping back.
- Android unit tests: **64 passed, 0 failed** (CursorMotionTest 12, including "moves in pairs give a pointer that never stands still or jumps" and "a stop eases back without a jump").

### Test builds

- tc7: worktree `UScreen-tc7-wt`, branch `test/combined-cursor-tc7` (combined build `2851ac8` + `ae1d56b`), version `fd2b062-tc7`. uscreen `f9561164`, helper `34d43168` (us1's, unchanged), APK `437f2340`.
- **tc8 (running now):** same branch + `d7bc055`, version `c1513bd-tc8`, unit `uscreen-tabletcursor8`. uscreen `79af94d1`, helper `34d43168`, APK `c630539f`.
- Back to the combined build: `systemctl --user stop uscreen-tabletcursor8`, then `systemd-run --user --unit=uscreen-sync108 --collect --setenv=USCREEN_CURSOR_EVENTS=1 ~/.local/share/uscreen-research/108/build-us1/uscreen --helper ~/.local/share/uscreen-research/108/build-us1/evdi_helper start` (the app is reinstalled on version mismatch).

### Cost, and what's left

- **The cost is about 30 ms of wait.** The pointer is drawn where the computer's pointer was about 10 ms before the refresh starts, measured on the fastest-move clock. Round 2 aimed 20 ms ahead but stalled. The absolute motion-to-photon time is not measured, because the two clocks are not synced; the parts are: link delay over the fastest move p50 14 ms, wait 28–31 ms, about one to two refreshes to the screen.
- If it feels behind, the wait share (`DELAY_QUANTILE`, 0.9) can come down, at the cost of some stalls.
- **Removing the pairs at the source** needs the cursor off the adb link, for example a direct Wi-Fi or USB-network socket. Not started.
- 2–4% of refreshes still stand still while moving (8–20 of 452).

### Round 4: frame rate to 60, encode without the GPU copy (17 Dec 2026, 14:10–14:57 IST)

Harsh (08:58 UTC) on tc8: "It's much smoother. But still 41 frames per second... My current laptop is 60 frames per second and this one is 41 frames per second with a little bit of delay, but that's microscopic."

### Measured on tc8 first (`fps_measure.sh`: mpv `testsrc2` 1000x700 at 60 fps on the tablet, 10 s sample)

| Profile | Screen | Grabs/s | Frames sent/s | TRUE E2E | Notes |
| --- | --- | --- | --- | --- | --- |
| power-saver | moving | 58–59 | ~56–57 | 76–88 ms | encode 39–48 ms of it |
| power-saver | still | 0 | 30 (keepalive 33 ms) | ~76 ms | |
| balanced | moving | 58–59 | ~57 | 69–72 ms | grab and convert halved |
| performance + `--max-performance` | still | 0 | ~56 | | keepalive 16 ms |
| performance + `--max-performance` | moving | 39–58 | unstable | 63–119 ms, p95 to 160 | rejected |

- **Why the counter read 30–41:** moving only the mouse changes nothing in the video now (the arrow is the tablet's own layer), so the stream sends keepalive frames at 30 a second. ffmpeg's "fps=" is an average since start.
- **What caps it:** every frame goes into the FIFO as 6 MB of raw NV12, and ffmpeg copies it into a GPU surface (`hwupload`, about 10–11 ms) before encoding. ffmpeg CLI: 68 fps with upload, 243 fps when the frame is uploaded once.

### Copy-free encode bench (`zc/zcbench.c`, libavcodec h264_vaapi, 2560x1600)

| Mode | fps flat out | Copy | Frame ready → packet avg | Paced 60 fps |
| --- | --- | --- | --- | --- |
| upload (today) | 64.7 | 9.9 ms | 15.5 ms | 15.8 ms |
| userptr (copy-free) | 183.5 | none | 5.5 ms (p95 5.7) | 5.8 ms |

No frame was held back in either mode. The two bitstreams were byte-identical (md5 `f47604f250bcc11c25c1f02a14dfae1c`).

Ruled out: `h264_qsv` won't open (no runtime installed); `/dev/udmabuf` is root:kvm; `-low_power 1` isn't supported for H.264 here.

### The change (branch `exp/zero-copy-encode`, commit `684801a`, off tc8 `c1513bd`, not pushed)

- With `USCREEN_HELPER_ENCODE=1`, `evdi_helper` wraps its three NV12 buffers once as VA surfaces (`VA_SURFACE_ATTRIB_MEM_TYPE_USER_PTR`; buffers now page aligned). libavcodec h264_vaapi encodes straight from them. Settings match the ffmpeg path: CQP qp 24 (`USCREEN_HELPER_QP`), no B-frames, keyframe every second, BT.709 tags, low delay. Every FIFO open forces a keyframe.
- The helper writes the packets into the FIFO as AVI `00dc` chunks behind a small AVI header. The daemon (`spawn.rs`) then runs `cat <fifo>` instead of ffmpeg, so `read_loop`, the AVI demuxer and the supervisor are unchanged.
- If a buffer can't be wrapped, the helper falls back to copying into the GPU (logged as "copy"). A mode change tears the encoder down before the buffers are freed.
- Off by default: without the variable everything runs as before.

### Result on the tablet (unit `uscreen-zc1`, from 14:55 IST, performance profile chosen by Harsh at 14:51)

| | tc8 | zc1 |
| --- | --- | --- |
| Frames sent/s, screen still | 30 (power-saver) | 60 |
| Frames sent/s, screen moving | ~56–57 | 59–60 (297–301 per 5 s) |
| Encode per frame | ~10 ms copy + encode | 4.9–5.9 ms, 0 copies |
| TRUE E2E, moving | 76–88 ms (power-saver), 63–119 ms (performance) | 34–37 ms, p95 43–53 ms |
| TRUE E2E, still | ~76 ms | 41–50 ms |
| Encode → display | | p50 27 ms (tablet decode + draw ~20 ms) |

### Test build

- `build-zc1`: uscreen `887d9be0`, helper `249a1e7c`. The tablet keeps the tc8 app (`c1513bd-tc8`, APK `c630539f`).
- The host is built with version string `c1513bd-tc8` on purpose: a host/app version mismatch makes the daemon reinstall the app with `adb install -r`. The protocol is unchanged.
- Run: `systemd-run --user --unit=uscreen-zc1 --collect --setenv=USCREEN_CURSOR_EVENTS=1 --setenv=USCREEN_HELPER_ENCODE=1 ~/.local/share/uscreen-research/107/build-zc1/uscreen --helper ~/.local/share/uscreen-research/107/build-zc1/evdi_helper start`
- Back to tc8: `systemctl --user stop uscreen-zc1`, then `systemd-run --user --unit=uscreen-tabletcursor8 --collect --setenv=USCREEN_CURSOR_EVENTS=1 ~/.local/share/uscreen-research/107/build-tc8/uscreen --helper ~/.local/share/uscreen-research/107/build-tc8/evdi_helper start`

### Bugs and lessons

- **Compiling slowed the tablet.** The two `cargo build --release` runs (14:47–14:54 IST) pushed the load to 14; tc8's lag rose to 300–550 ms and Harsh saw the counter at 37, 16 and 3. Builds during his use should run under `nice -n 19` with fewer jobs.
- `spawn-at --monitor 1` put the test window on monitor 0; `--area unbounded --pos` was used instead.

### Round 5: 90 fps, frames sent as soon as ready, auto-tune, one update command (17 Dec 2026, 15:00–16:50 IST)

Asked by Harsh at 16:00 IST: zc1 feels "like a native display" with no artifacts; he wanted the
tray fixed, 90 fps (it idled around 50 at a 90 setting), an auto-tune button or command, more
lag cuts that don't risk stability, and the settings app, daemon and tablet app always on one
version. Everything below is on branch `exp/zero-copy-encode`, commit `d1dda42` (off `684801a`),
not pushed. Test daemons ran as separate user units from `~/.local/share/uscreen-research/107/`;
his `~/.local/bin` binaries and installed APK were not touched.

### Tray menu

- "Graphics tablet mode (pen only, no second screen)" did nothing because it changed the global
  input mode while the connected tablet had its own saved mode, which wins. It now changes the
  connected tablet's own mode (or the global one when the tablet has none).
- Verified by sending the menu's click event over D-Bus (dbusmenu `Event` on item 3) on unit
  `uscreen-zc2`: first click logged "Tray: tablet DEVICE_SERIAL switched to Stylus (its own saved
  mode)" and the item showed as ticked; second click switched back to Display and the stream
  recovered.
- "Show Window" is now "Show Settings".

### 90 fps

- New `host/src/net/adb/display.rs` reads `adb shell dumpsys display` and takes the highest rate in
  the `supportedModes` lines. The SM-X616B reports 90, 60 and 30 Hz (active mode vsync 90), so the
  value is right, not a low default. It is saved once as `max_refresh_hz = 90` in the tablet's
  profile, the frame rate is capped to it ("Frame rate capped at …" when it would be higher), and
  the settings app only offers rates up to it, with a line "This tablet's display goes up to N Hz".
- Idle was capped near 50 fps by the keepalive (a duplicate frame every 16 ms in Max Performance
  mode, which the writer treated as the only clock). A keepalive of 16 ms or less is now off, so an
  idle screen follows the real frame clock.
- Result (unit `uscreen-zc2`, 16:16 IST, 90 fps, Max Performance): idle about 445–451 frames per
  5 s on the tablet, about 90 fps (was about 49); moving test picture 88.3 grabs/s, true end to
  end 36.0 ms (p95 about 42), encode to display p50 23.5 ms, tablet decode and render p50 17.2 ms.

### Lag cut: send each new frame as soon as it is ready

- The writer used to wait for the next tick of its frame clock before it sent a new frame, so a
  frame that was ready just after a tick waited up to a whole period (11 ms at 90 fps). Now, when
  the helper encodes, it wakes as soon as a new frame is ready and sends it, with a floor of 85 %
  of a period since the last write so frames never bunch up (the reason for strict pacing in
  experiment 16). After a new frame it holds the keepalive tick back by 1.5 periods, so a duplicate
  never slips in just before the next new frame.
- A/B on the same moving test picture, 10 s samples:

| Build | grabs/s | FIFO stage p50 | Host total p50 | True end to end p50 (p95) |
|---|---|---|---|---|
| zc2, frame clock | 88.3 | 12.1 ms | 15.4 ms | 36.0 ms (about 42) |
| zc2f, send on fresh, first try | 88.4 / 84.9 | 9.4 / 10.2 ms | 13.0 / 13.9 ms | 33.1 / 34.3 ms (40.0 / 46.8) |
| zc2f2, plus keepalive hold | 87.2 / 89.2 | 6.0 / 5.7 ms | 9.4 / 9.2 ms | 30.2 / 30.0 ms (38.5 / 37.9) |

- Stability: three more 10 s motion runs over about 4 minutes gave 87.2, 87.1 and 84.8 grabs/s and
  29.9, 30.2 and 30.7 ms (p95 38.0, 36.3, 50.9; the 50.9 is one stall in that window). Idle stayed at
  about 90 fps. No warnings in the log except the existing "Codec config not available after 5s"
  at each start. Load average 2.6.
- It is on by default when the helper encodes; `USCREEN_WRITE_ON_FRESH=0` turns it off.

### Zero-copy encoding on by default

- Before, the copy-free encoder from round 4 ran only with `USCREEN_HELPER_ENCODE=1` in the
  environment, so an update would have lost it. It is now on by default for h264_vaapi when the
  helper binary was built with libavcodec. The helper carries a marker string
  (`USCREEN_CAPS=helper-encode-v1`) that the daemon looks for in the binary, so it never has to run
  the helper to ask. The helper launch and the encoder start ask the same function, so they can't
  disagree about what goes through the FIFO. `USCREEN_HELPER_ENCODE=0` turns it off.
- The 10-bit setting doesn't block it: h264_vaapi never streams 10-bit here (Harsh's profile has
  10-bit on, which only applies to NVENC HEVC).
- `make build-helper` builds the encoder in when `pkg-config` finds libavcodec, libavutil and libva,
  and leaves it out otherwise (`-DUSCREEN_NO_HELPER_ENCODE`). The portable release build always
  leaves it out, so the release keeps no ffmpeg library dependency.
- Verified: build `build-zc3` with no environment variables logged "Encoder runs in the helper
  (zero-copy)" and "writer wakes on each fresh frame", 87.8 grabs/s, 30.3 ms (p95 37.2). The same
  daemon with a helper built without the encoder fell back to ffmpeg and streamed normally (about
  450 frames per 5 s idle).

### Auto-tune (`uscreen tune`)

- New command. It saves the tablet's profile to `~/.local/share/uscreen/tune-backup-SERIAL.toml`,
  plays a full-screen moving test picture on the tablet with mpv, and for each setting writes the
  profile, restarts the stream (`RESTART_WAIT`), waits until frames arrive again, and reads the
  daemon's frame rate and true end-to-end lag (`LATENCY`). Order: encoders (VAAPI H.264, HEVC,
  HEVC 10-bit where supported, NVENC when present, x264 only with `--software`), then quality
  18/21/24/27, then the bitrate ceiling (skipped for h264_vaapi, which runs at constant quality).
  The original profile goes back at the end, on Ctrl+C and on errors; `--apply` keeps the winner.
- Run 1 (16:34) was wrong: it measured during the restart gap (a stream restart takes about 8 s
  here before frames come back), so H.264 read 25.6 fps and 126 ms, and HEVC 10-bit read 0 fps
  because this computer's VAAPI HEVC is 8-bit only. Fixed: wait for frames, 2 s warm-up, probe
  10-bit first, one throwaway warm-up run, relative floor when nothing reaches 90 % of the target,
  and tune prints only warnings from the daemon modules.
- Run 3 (16:42, 6 s per setting):

| Setting | fps | Lag p50 (p95) |
|---|---|---|
| h264_vaapi quality 24 | 84.5 | 33.7 ms (43.8) |
| hevc_vaapi quality 24 | 90.0 | 65.0 ms (74.1) |
| hevc_vaapi 10-bit | skipped, 8-bit only here | |
| h264_vaapi quality 18 | 85.3 | 28.3 ms (35.7) |
| h264_vaapi quality 21 | 85.0 | 28.4 ms (34.7) |
| h264_vaapi quality 27 | 85.0 | 29.7 ms (36.1) |

  Winner: h264_vaapi quality 18 (sharpest within 2 ms of the lowest lag). HEVC holds 90 fps but
  roughly doubles the lag, because it runs through ffmpeg instead of the copy-free path. Not
  applied: Harsh's profile stayed at quality 24; `uscreen tune --apply` would switch it. After
  each run `config.toml` was compared with the backup taken at 16:34 and matched exactly.
- No button in the settings app yet; that is the next step if he wants one.

### One version everywhere

- "-dirty" in a version only means the build had uncommitted changes. The settings app showed a
  different version because it was built at another time from another tree than the daemon.
- The daemon answers a new `VERSION` control command, and the settings app's Health page now
  shows its own version next to the daemon's and the tablet app's.
- `make update` runs `build-all.sh`, which builds and installs the daemon, helper and settings app
  together (at low CPU and disk priority, so a running stream keeps up), restarts
  `uscreen.service`, and then waits up to 90 s for each connected tablet to report the host's
  version. The daemon already installs the bundled APK on any tablet whose app version differs,
  so the host updates the tablet, which is the flow Harsh asked for. Not run on his install yet,
  because it overwrites `~/.local/bin`.

### Lag research on the tablet side

- The tablet app already sets every low-latency decoder option there is (`KEY_LOW_LATENCY`,
  latency 0, realtime priority, operating rate, Samsung, Qualcomm and MediaTek vendor keys) and
  renders on its own top-priority thread straight to the surface. The panel already runs at 90 Hz
  while streaming, so asking for 90 Hz again would add nothing.
- The remaining about 17 ms on the tablet is decode plus waiting for the 90 Hz screen refresh, close
  to the floor. The host side is now about 9 ms. Most of what is left is the Wi-Fi link (about
  6 ms) and the tablet.

### Tests and builds

- `cargo test -p uscreen`: 240 passed, 0 failed, 2 ignored (new: 3 display parsing, 4 tune, 2
  helper-encode decision). Release build with no warnings. Helper builds with `-Wall` both with
  and without the encoder. Settings app: TypeScript check and `cargo check` pass; not built or
  installed.

### Bugs and lessons

- The writer's log line printed "85%%" literally (a `%%` inside a string passed through `%s`);
  fixed.
- First version of the default switch refused helper encoding whenever 10-bit was on, which is
  Harsh's setting; it now asks whether 10-bit would really be used.
- A tune run must wait for the stream to come back after each restart; measuring on a timer read
  the restart gap as a slow encoder.

### Rollback

- Test units: `uscreen-zc3` (current, `build-zc3`), `uscreen-zc2f` (send-on-fresh by variable,
  `build-zc2/evdi_helper_fresh`), `uscreen-zc2` (frame clock, `build-zc2/evdi_helper`), plus
  `build-zc1` and `build-tc8`. Code: `git revert d1dda42` on `exp/zero-copy-encode`. Config
  backups: `~/.local/share/uscreen-backups/config-before-zc2-1616.toml`,
  `config-before-tune-1634.toml`.

### Round 6: tray with three modes, documentation, install (17 Dec 2026, 17:00–17:40 IST)

Harsh's ask (17:00 IST), in short: the tray's setting names are too long and it does not show all
the modes; there are three modes (touchpad, screen, graphics tablet), and graphics tablet mode has
three pen styles underneath (pen, mouse, dynamic); keep the menu short, a long name may take two
lines. Then document everything from the session everywhere the docs live, then install for real and
restart the daemon, which was off.

### Tray design (commit `006d567`)

```text
Tablet connected
(•) Screen
( ) Touchpad
( ) Graphics tablet
    Pen: Mouse  >   Pen / Mouse / Dynamic     (only in graphics tablet mode)
Show Settings
Stop Daemon (Quit)
```

Choices made, each with how to undo it:

| Choice | Why | Undo |
| :-- | :-- | :-- |
| Three modes as one radio group | Shows which mode is on and offers Touchpad, which the old checkbox could not | revert `006d567` |
| Pen styles in a submenu, shown only in graphics tablet mode | They only matter there; keeps the menu at 7 lines in the other modes | in `tray.rs`, set the `SubMenu`'s `visible` to `true` |
| Submenu label "Pen: <style>" | Reads the current style without opening the submenu | `tray.rs`, `label` of the `SubMenu` |
| Names Pen / Mouse / Dynamic | Same names as the settings window (`STYLUS_STYLES` in `options.ts`) | `PEN_STYLES` in `tray.rs` |
| Dynamic greyed out off GNOME Wayland | It cannot work there and acts as Mouse | `enabled` in the pen `RadioGroup` |
| State line "Tablet connected" / "No tablet connected" | The mode is already the ticked radio item; the old line ran to 45 characters | `state_line()` |
| Tooltip "Graphics tablet, Pen: Dynamic" | The mode at a glance on hover | `mode_line()` |
| Saved on the tablet's own profile when it has its own value, the global default otherwise | Same rule as the round 5 fix of the old switch, now for both mode and pen style | `daemon/mod.rs`, the `TrayRequest` handler |
| Settings window left as is | It already has the three modes as one segmented control and shows only the active mode's settings | — |

No label needed two lines: the longest is "Graphics tablet" (15 characters).

### Verified (test unit `uscreen-zc4`, build `build-zc4`, 17:07–17:09 IST)

Read over D-Bus (`com.canonical.dbusmenu.GetLayout`) and clicked with `Event ... clicked`:

1. Start: Screen ticked, the Pen submenu hidden, "Tablet connected".
2. Graphics tablet: ticked, submenu shown as "Pen: Mouse"; config: the tablet's own
   `input_mode = "stylus"`; log "Tray: tablet ... switched to Stylus (its own saved mode)".
3. Dynamic: submenu "Pen: Dynamic"; config `stylus_style = "auto"` on the tablet's profile.
4. Touchpad: ticked, submenu hidden again.
5. Back to Mouse and Screen: config back to `display` / `mouse` (as before the test, from the backup
   `config-before-tray-1710.toml`); stream back at 89 frames a second, pen and touch remapped to
   DVI-I-1, zero-copy and send-on-fresh in the log.

`cargo test -p uscreen`: 241 passed, 0 failed, 2 ignored (one new test, `menu_names_are_short`, and
`the_tray_sets_the_global_mode` replacing the old Stylus-toggle test). Release build clean.

### Documentation added in this round

- Record 107 (this file) and its site page, regenerated with `node scripts/convert-experiments.mjs`.
- `CHANGELOG.md`, Unreleased: the user-visible changes of rounds 2 to 6.
- `docs/features.md`: the tray row and a tray section (rounds 5 sections were added earlier).
- Site: `concepts.md` (choosing a mode from the tray), `commands/tune.md` (new) and the command
  index, `update.md` (`make update`), `troubleshooting.md` (`status=203/EXEC`).
- The site is published at https://harshp2008.github.io/UScreen-Pro/ by the Docs workflow on a push
  to `main` only. Nothing was pushed, so the online copy does not have these pages yet.

### Install (17:12–17:26 IST, version `d5eea79`)

Backups first, in `~/.local/share/uscreen-backups/before-install-1712/`: the old `uscreen`,
`evdi_helper`, `uscreen-pro-gui` and `app-debug.apk` (all `f99fb67`, 24 Nov), the old
`uscreen.service`, its drop-in folder (`10-compositor-safety.conf`, `override.conf`) and
`config.toml`.

Steps, from the worktree `UScreen-zerocopy-wt`, branch `exp/zero-copy-encode`:

1. `make update` (with `JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64`, `CARGO_BUILD_JOBS=2`,
   `nice -n 19 ionice -c 3`). Log: `~/.local/share/uscreen-research/107/install/make-update.log`.
2. Service: copied the repo's `scripts/uscreen.service` over the installed one (the installed one
   still had the old Documentation link and the `ExecStop` that round 1.2.18 removed), deleted the
   stale `override.conf`, then `systemctl --user daemon-reload`, `reset-failed`, `start`.

Problems met on the way, and what fixed them:

| Problem | Cause | Fix |
| :-- | :-- | :-- |
| Gradle: "SDK location not found" | `android/local.properties` is git-ignored, so a new worktree has none | copied it from another worktree (`sdk.dir=~/Android/Sdk`) |
| GUI step: `sh: 1: tauri: not found` | the worktree's `uscreen-pro-gui` had no `node_modules` | linked the main checkout's `node_modules` for the build (its `package.json` and `package-lock.json` are byte-identical), removed the link afterwards |
| An extra build step I tried made two empty folders and removed `target/release/evdi_helper` | `BIN_DIR` in the Makefile breaks on the space in `GITHUB PROJECTS` | removed the step (step `[1b/4]` already builds and installs the helper) and the two empty folders |
| `uscreen.service` failed with `status=203/EXEC` | `override.conf` (4 Nov) pointed at `UScreen/target/release/uscreen`, which no longer exists | deleted it; see the troubleshooting page |

Results, read at 17:24–17:26 IST:

- `uscreen --version` and `VERSION` over the control socket: `d5eea79`. The settings window was
  reopened by `make update`; its version check printed "desktop app + daemon: d5eea79".
- `uscreen.service` active, no `203/EXEC`; the helper runs from `~/.local/bin/evdi_helper` at 90 fps.
- The tablet connected over USB, the daemon saw `c1513bd-tc8 != d5eea79` and updated the tablet app
  in 27 s ("updated c1513bd-tc8 -> d5eea79"); the tablet then reported `d5eea79`.
- Log: zero-copy encode (`h264_vaapi 2560x1600 qp 24 at 90 fps`, 0 frames copied, about 5.1 ms per
  frame), send-on-fresh with an 85 % floor, pen and touch mapped to DVI-I-1.
- `LATENCY 1`: 85 samples in the second, true end-to-end p50 30.8 ms, p95 33.7 ms.
- Tray over D-Bus: "Tablet connected", Screen ticked, Touchpad, Graphics tablet, "Pen: Mouse"
  hidden, Show Settings, Stop Daemon (Quit).

To roll back: stop `uscreen.service`, copy the files in `before-install-1712/` back to
`~/.local/bin/`, `~/.local/share/uscreen/` and `~/.config/systemd/user/` (all but `override.conf`, which is the broken one), then
`systemctl --user daemon-reload` and start it; the daemon reinstalls the old tablet app by itself.

### Today's full chain (17 Dec 2026)

1. **Shell freezes (00:30–01:40 IST).** gnome-shell had grown to 2.1 GB in 4.5 days. Cause found in
   spawn-at: its per-window record was never deleted when a window closed. Fix on spawn-at branch
   `fix/window-state-leak` (delete the record on close), documented on the spawn-at site, installed
   with a backup, not pushed. A Top Bar Organizer tray loop was also found; its fix waits for Harsh.
2. **Cursor trails.** They come from `MUTTER_DEBUG_DISABLE_HW_CURSORS=1`, which UScreen needed so the
   cursor appeared in its capture. Baseline (round 1): about 75 ms laptop to tablet, about 37 fps,
   cursor about 10 updates a second.
3. **Tablet-drawn cursor (rounds 2–3, tc7 and tc8).** The tablet now draws the cursor itself from
   the cursor events UScreen already receives, so the software-cursor flag could go (Harsh removed it
   and rebooted). Round 3 found cursor moves arriving in pairs over adb and drew between moves, so
   the cursor stopped hopping. No trails since.
4. **Copy-free encode (round 4, zc1).** The helper encodes H.264 itself from its own buffers, so no
   6 MB raw frame goes through the FIFO and no GPU upload copy is made. 60 fps and 35–50 ms; Harsh:
   "really smooth… feels like a native display", no artifacts.
5. **Round 5 (this round).** Tray fixed, frame rate capped to the tablet's real 90 Hz and idle at 90,
   send-on-fresh pacing (about 30 ms end to end), zero-copy on by default, `uscreen tune`, and
   `make update` keeping the daemon, settings app and tablet app on one version.

Overall today: laptop-to-tablet lag about 75 ms to about 30 ms, frame rate about 37 to 85–90 fps, no
cursor trails. All of it is on branches; the only push was the backup branch Harsh asked for (wip/dynamic-pen-gnome-only-2026-11-24).


## Not verified

- Harsh's feel on the layer build (tc4) and on prediction (tc5).
- The whole laptop-to-tablet delay with the new layer, end to end (needs a camera or a shared clock).
- The test cases: an app with its own cursor picture, a game that hides the cursor, pointer lock,
  full screen on the tablet, S Pen hover, shape changes, crossing between screens.

- Harsh's own look at the picture (artifacts, counter).
- zc1 on the power-saver or balanced profile.
- That the forced keyframe on a FIFO reopen is an IDR (the first open decoded fine).
- Long runs, sleep and resume, and a display mode change with the helper encoding.

## Sources

- [`experiments_and_findings/107_cursor_research_baseline.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/107_cursor_research_baseline.md)
