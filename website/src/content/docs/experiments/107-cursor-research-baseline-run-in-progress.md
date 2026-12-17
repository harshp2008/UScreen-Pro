---
title: "107 Cursor research, baseline run (in progress)"
sidebar:
  order: 63
  label: "107 Cursor research, baseline run (in progress)"
---

Goal: find a proper fix for the cursor trails (leftover cursor dots on the laptop screen) without
making the move between screens slow again, which past cursor fixes did. Trails come from the
software-cursor setting `MUTTER_DEBUG_DISABLE_HW_CURSORS=1`, which UScreen needs so the cursor
shows up in its capture. Nothing in UScreen is changed in this record. It measures today's setup,
so that any fix can be compared against it.

| Field | Value |
| :-- | :-- |
| **ID** | 107 |
| **Date** | 2026-12-17 |
| **Build** | `f99fb67-dirty` (the owner's build, host and tablet app) |
| **Verdict** | baseline about 75 ms and 37 fps; normal cursor sends 46 to 60 moves a second with no trails; tablet-drawn cursor built, not yet tried on the tablet |
| **Raw results** | kept on the laptop, not published |

## What was tested

### Version-mismatch incident (bugs B1 and B2)

A clean test build of the host (`f99fb67`) was started next to the tablet app, which was built from
the owner's tree (`f99fb67-dirty`). The host saw the two versions differ and reinstalled the
owner's saved tablet app on its own, with no question. That app was the same build already on the
tablet, so nothing changed there. The test host also never showed a picture. The tablet showed
"waiting for UScreen desktop" and a version mismatch, and the owner noticed it.

Fix: the test daemon was stopped, and the owner's own binary was started again as a transient user
unit. From then on, tests run only with the owner's own build.

- **B1:** a host whose version differs from the tablet app reinstalls the app on its own during a
  normal start.
- **B2:** `uscreen.service` has a drop-in that points at an empty `target/release` folder, so the
  service fails to start (203/EXEC).

### Idle latency from the daemon's own log

Owner's build, software cursor on, idle desktop, no mouse test. Two samples, 01:53:14 and
01:53:19 IST.

| Measure | p50 | p95 |
| :-- | :-: | :-: |
| encode to display | 28.6 / 29.5 ms | 35.7 / 35.4 ms |
| tablet decode + render | 20.3 / 21.1 ms | 26.1 / 26.3 ms |
| TRUE end to end | 72.6 / 75.1 ms | 90.8 / 88.8 ms |
| request to ready (helper) | 14.9 / 15.4 ms | 204.8 / 198.3 ms |

### Owner's hands-on check (01:54 IST)

The owner used the tablet with his own build: mouse movement fine, no trails seen at that moment.
He notes the trails may come back later, since earlier they built up over a long session.

### Mouse sweep (01:56 to 01:57 IST)

Run after the owner said yes. `uscreen doctor --latency --secs 10` moves a synthetic mouse across
both screens. Config 2560x1600 at 60 Hz, `h264_vaapi`, stream scale 1, power profile
`power-saver`, tablet over USB.

| Run | Frames acked | encoder to screen p50 / p95 | capture-ready to screen p50 / p95 | host stages p50 / p95 |
| :-- | :-: | :-: | :-: | :-: |
| continuous motion | 375 | 28.9 / 36.3 ms | 75.9 / 92.5 ms | 49.4 / 69.5 ms |
| sparse (one step per 100 ms) | 372 | 29.3 / 35.9 ms | 75.1 / 96.6 ms | 47.5 / 70.4 ms |

Both runs exited cleanly, the daemon stayed running, and its log had no error, warning, mismatch
or install line in those minutes.

### Where the laptop-side time goes

Read from the daemon's own stage breakdown, logged every 5 s, eight breakdowns during the sweep.

| Stage | p50 range | p95 range |
| :-- | :-: | :-: |
| waiting for a new picture from the virtual screen | 35.4 to 130.5 ms | 211.7 to 216.1 ms |
| grab | 0.3 ms | 0.4 to 0.5 ms |
| convert | 1.1 to 1.5 ms | 1.8 to 4.3 ms |
| fifo | 11.6 to 14.1 ms | 19.8 to 22.2 ms |
| encode | 47.9 to 48.6 ms | 50.6 to 53.3 ms |
| laptop total | 45.1 to 49.7 ms | 64.0 to 73.2 ms |

The virtual screen handed over only 8.4 to 11.0 new pictures per second while the mouse swept.
The running encoder already uses its low-delay settings (no B-frames, queue depth 1, no input
buffering).

## Result

- Measured: about 37 frames per second reached the tablet, against a configured 60.
- Measured: the host side is the larger share, about 48 ms of the about 75 ms. Encoder to tablet
  screen is about 29 ms.
- Measured: continuous and sparse motion give nearly the same numbers.
- Read from the log: the encode stage alone is about 48 ms and almost constant, nearly all of the
  laptop time. Grabbing and converting take under 2 ms.
- Read from the log: about 10 new desktop pictures per second reached the encoder during the
  sweep, so most frames the tablet receives are repeats. With the software cursor, the cursor on
  the tablet can only move that often, and each move also waits for the encoder.
- A cursor drawn by the tablet from the pointer position UScreen already receives would wait for
  neither. That supports a tablet-drawn cursor, but it is not tested yet.
- This is the baseline a cursor fix has to match or beat.

## Before any change: the working version is safe

The owner's 13 uncommitted files from 24 November were copied to a backup folder on the laptop.
With his yes, they were also pushed to GitHub as the branch `wip/dynamic-pen-gnome-only-2026-11-24`
(`aa6b0c9`). All the work below starts from that branch, so his working version can always be
rebuilt.

## Feasibility check: does the laptop send cursor events with the normal cursor? (11:18 to 11:20 IST)

The owner removed `MUTTER_DEBUG_DISABLE_HW_CURSORS=1` and rebooted. His own UScreen build was then
started with `USCREEN_CURSOR_EVENTS=1`, which asks EVDI to report the cursor instead of painting it
into the picture.

- Measured: 469 cursor events in about 15 seconds of mouse movement on the tablet screen. 448 were
  moves and 21 were shape or visibility changes.
- Measured: about 46 to 60 moves a second while the mouse moved. The software cursor managed about 10.
- Read from the log: the cursor is 64 by 64 pixels, its hot spot is the top-left corner, and it is
  reported hidden when the mouse leaves the tablet screen.
- Owner's check: no trails on the laptop screen.
- In this mode the tablet shows no arrow at all, because nothing draws it yet. That is what the
  build below adds.

## First build of the tablet-drawn cursor (11:25 to 11:38 IST)

Branch `feat/tablet-drawn-cursor`, commit `8a14e40`. Not pushed. Off unless
`USCREEN_CURSOR_EVENTS=1` is set.

- The helper passes each cursor move and cursor picture to the host as one line. A picture is sent
  once and then named by a short id.
- The host passes them to the tablet on the input connection, not behind the video, and always
  keeps only the newest position.
- The tablet app draws the picture in a see-through layer over the video. The layer ignores touch
  and pen, so input works as before.
- Tests: host 225 passed, 0 failed, 2 ignored (7 new). App 4 passed, 0 failed (4 new).
- A separate test build, version `8a14e40-tc1`, is kept outside the owner's install folders. His
  own files are unchanged.

Planned checks on the tablet, waiting on the owner's yes:

1. The arrow follows the mouse and leaves no ghost on either screen.
2. The shape changes over text, links and window edges.
3. An app or game with its own cursor picture shows that picture, not the GNOME arrow.
4. A game that hides the cursor and draws its own shows only one cursor.
5. Pointer lock (relative mouse) hides the cursor.
6. A full-screen window on the tablet leaves the laptop's top bar in place.
7. S Pen hover does not add a second dot.
8. Delay compared with the baseline above.

To go back: stop the test build and start the owner's own build. The version check then puts his
24 November app back on the tablet by itself.

## Not verified

- What the 48 ms encode stage actually measures and why it is so steady. Not checked.
- Whether the power-saver profile adds to it. Not checked.
- When the trails come back, and after how long a session.
- How long the cursor takes to cross between screens, and whether it stutters.
- The tablet-drawn cursor on the real tablet. Not run yet.
- Whether trails come back after days with the normal cursor.

## Sources

- `experiments_and_findings/107_cursor_research_baseline.md`
- `host/src/capture/helper.rs` (the `software_cursor` setting)


## Why the tablet-drawn cursor felt laggy, and the fixes (17 Dec 2026, 11:45 to 12:15 IST)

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

### Not verified yet

- Harsh's feel on the layer build (tc4) and on prediction (tc5).
- The whole laptop-to-tablet delay with the new layer, end to end (needs a camera or a shared clock).
- The test cases: an app with its own cursor picture, a game that hides the cursor, pointer lock,
  full screen on the tablet, S Pen hover, shape changes, crossing between screens.


## Round 2: fast moves hopped, frame rate, fake frames, dock (17 Dec 2026, 12:25 to 13:15 IST)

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

## Round 3: why the cursor still hopped, and the fix (17 Dec 2026, 13:20–13:46 IST)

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

## Round 4: frame rate to 60, encode without the GPU copy (17 Dec 2026, 14:10–14:57 IST)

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

### Not verified yet

- Harsh's own look at the picture (artifacts, counter).
- zc1 on the power-saver or balanced profile.
- That the forced keyframe on a FIFO reopen is an IDR (the first open decoded fine).
- Long runs, sleep and resume, and a display mode change with the helper encoding.
