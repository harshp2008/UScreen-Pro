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
