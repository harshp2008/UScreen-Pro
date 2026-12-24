---
title: "116 Pointer wiggle in Chrome, a pointer that vanished over the UScreen Pro window, and..."
sidebar:
  order: 77
  label: "116 Pointer wiggle in Chrome, a pointer that vanished over t"
---

Date: 18 December 2026, 16:00 to 16:35 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, GNOME 46 Wayland, AC power); tablet SM-X616B (Galaxy Tab S9 FE+), Android 14, on USB, as
DVI-I-1 2560x1600 at 90 Hz, scale 1.7486 (logical 1464x915 at 1920,81, right of the 1920x1080 laptop
screen). Starting code: `c29c9bb` (branch `perf/r115-tablet-lag`). New branch: `fix/r116-cursor-wiggle`
with `d6c5026` and `8169905`. GNOME Shell stayed the same process (PID 6613) through every install.

| Field | Value |
| :-- | :-- |
| **ID** | 116 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | do not build it now. The things that actually made Chrome feel bad were the pointer |
| **Raw results** | Kept in the repository under `experiments_and_findings/116_tools/`; not published. |

## What was tested

### What the owner reported (18 Dec, 16:02 and 16:10 IST)

1. In Chrome on the tablet, the mouse pointer "wiggles around when I move it. It's not following me."
   He uses a mouse, not the touchpad. The picture itself was sharp, at 84 frames per second.
2. Moving fast in a circle looks like a second pointer sits right behind the real one.
3. After the tablet app updated, the pointer was gone completely over the UScreen Pro window on the
   tablet, while it still showed over Chrome. He said this had happened before too.
4. He asked to evaluate sending only the changed parts of each frame, and treating a scroll as shifted
   pixels plus a new strip at the bottom.

The bar he set: Chrome is "the final boss". Test in real Chrome, smooth with no wiggle.

### How the tablet pointer works (for the rest of this record)

The pointer is not part of the video picture. GNOME tells the EVDI driver where the hardware pointer
is and what it looks like; `evdi_helper` passes that on; the daemon sends `cursor_shape` (the picture,
once per connection for each pointer id) and `cursor` (position, with the laptop's time) messages; the
tablet draws the pointer itself on a separate overlay layer (`CursorLayer`, a SurfaceControl) above
the video. `CursorMotion` decides where to draw it at each 90 Hz refresh from the moves that have
arrived. Before this record it drew slightly in the past and, when the newest move was older than the
moment being drawn, guessed a little ahead along the pointer's direction, then eased back if no new
move came.

### Problem 1: the wiggle



### Cause

With Chrome open on the tablet, GNOME itself reported pointer moves unevenly. The tablet's own stats
(CursorLayer, `adb logcat`) during his test showed the gap between moves on the laptop's clock at p90
31 to 50 ms, with single gaps of 40 to 160 ms. Without Chrome the same gap is 12 to 14 ms.

With gaps that long, the guess ran ahead, no new move came, the pointer eased back, then the real move
arrived and it jumped forward again. Forward, back, forward: that is the wiggle. The pointer was not
lagging behind the mouse so much as overshooting and correcting.

Example: the mouse moves right at 1000 px/s. A move arrives at x=500, then nothing for 120 ms. The old
code guessed up to x=560, eased back to x=500, then the next move said x=620 and the pointer jumped
there. On screen: right, left, right.


## Result

### Fix (`d6c5026`, "catch-up mode")

`CursorMotion` now keeps the 90th percentile of the last gaps between moves (laptop clock, pauses left
out). When it is over 30 ms the pointer makes no guesses at all: it waits behind the laptop by the lead
time plus that gap plus the usual lateness (at most 120 ms), so both moves around the drawn moment have
arrived, and it only draws between real moves. A gap up to twice that p90 does not count as the pointer
stopping. When the gaps get even again, the normal mode comes back by itself.

- Cost: while catch-up is on, the pointer is drawn up to about one gap later. That roughly matches the
  delay of the picture under the same load, so pointer and picture stay together instead of the pointer
  running ahead of the page.
- Files: `CursorMotion.kt` (mode and gap stats), `CursorLayer.kt` (logs gap p50/p90, how many moves
  were drawn in catch-up mode, and how often the pointer stood still while moving), and 2 new tests in
  `CursorMotionTest.kt` (no overshoot with uneven gaps; normal mode returns when gaps are even).
- Installed 16:10 on laptop and tablet. Backup first: `~/.local/share/uscreen-backups/before-install-1610-r116`
  (`c29c9bb` binaries, APK, config).

### Problem 2: the pointer vanished over the UScreen Pro window



### Cause

The tablet log said `No usable picture for pointer 3232256443` 1195 times. The laptop sends a pointer's
pixels only the first time it uses that id on a connection (`cursor_ids_sent` in
`host/src/input/server.rs`); after that only the id. On a fresh connection, the first `cursor_shape`
often arrives before the tablet's connection screen has set `cursorSink`, and
`TouchCapture.handleCursorShape` returned early when there was no sink, before caching the pixels. So
that one pointer (the plain arrow, which is what the UScreen Pro window shows) never had a picture on
the tablet, and it was hidden every time it was used, until the app restarted. Chrome's I-beam and hand
came later, after the sink existed, so they worked. This is why it "happened before too": any update or
reconnect could hit it, depending on which pointer was showing at that moment.

Checked and ruled out: the laptop and tablet both clear their pointer caches at 64 ids, in step (only new
ids carry pixels, and both sides reset together), so there is no drift there. The `ON_CURSOR_SET
enabled=0` events are the pointer leaving the tablet screen, not GNOME falling back to a software pointer,
and GNOME Shell had no `MUTTER_DEBUG` variables set.

Reproduced on the `d6c5026` app with a scripted test mouse hovering over the UScreen Pro window: the
missing-picture count went from 1195 to 1689.

### Fix (`8169905`)

In `TouchCapture.kt`:

1. Cache the picture before looking for a sink.
2. Remember the last shape; when `cursorSink` is set later, show that shape at once.
3. If an id still has no usable picture, draw a built-in arrow (white with a black outline, 32x48, tip
   at 2,2; `CursorOverlayView.fallbackArrow()`) instead of hiding the pointer, and log that once per id.
4. Forget the last shape when the connection closes or fails.

Gradle: `testDebugUnitTest` and `assembleDebug` passed, 73 tests, 0 failures (HostLinkTest 16,
TouchpadEngine 19, CursorMotion 14, TapGate 4, CursorPixels 4, ParameterSetScan 5, ClassicPad 3,
NativeTap 3, PenTilt 3, LinkChange 2).

Installed 16:22 to 16:25 with `make update`; the tablet updated itself at 16:25:07. Backup first:
`~/.local/share/uscreen-backups/before-install-1622-r116b` (`d6c5026` `uscreen`, `evdi_helper`,
`uscreen-menu`, `uscreen-pro-gui`, `config.toml`, the APK pulled from the tablet, the host copy of the
APK, `SHA256SUMS`). GNOME Shell stayed PID 6613; 0 `flip_done` timeouts in the kernel log.

### Result (scripted test with a virtual mouse, owner's OK at 16:19)

- Since 16:25:09: zero "No usable picture" lines and zero built-in-arrow lines, so every pointer had its
  real picture.
- Screenshots taken on the tablet with the pointer parked at 2652,538 and moved away, then compared:
  a real arrow with its black outline over the UScreen Pro window, and the I-beam over Chrome.
- Note: `make update` also restarts the UScreen Pro window, which reopens on the laptop screen. It was
  moved back to the tablet with Super+Shift+Right and is maximized there, as before.

### Problem 3: the second pointer behind the first

Test: 6 tablet screenshots during fast circles (2 turns per second, radius 300 px) over Chrome, each
compared with a still background shot, counting separate blobs of changed pixels.

- 5 of 6 screenshots: exactly 1 pointer.
- 1 of 6: 2 blobs right next to each other, most likely one arrow cut in two by the screenshot.
- So no second pointer is baked into the video picture, and the overlay draws one pointer.

Likely cause of what he saw: the old overshoot and snap back from problem 1 (the pointer was on screen
in two places within a few frames), which catch-up mode removes. Persistence of vision at 90 Hz can also
look like a trail. Not fully proven: a screenshot cannot show what the eye blends across frames.

CursorLayer stats during the circles (after both fixes, Chrome on the tablet, no other load):
gap p50 11 ms, p90 13 ms; catch-up was on for 16 moves in the first window, then 0; "stood still while
moving" 25 of 451 frames, then 10 of 451. With even gaps the normal mode is in charge, as intended.

### Evaluation: send only what changed, and scroll as shifted pixels

Measured from the daemon and helper stats during the test (16:25 to 16:31, h264_vaapi zero-copy, QP 24,
90 Hz), per frame:

| Stage | p50 | Notes |
|---|---|---|
| grab | 0.2 ms | |
| convert to NV12 | 0.5 to 1.8 ms | already converts only the rows that changed |
| encode (GPU) | about 5 ms | whole frame |
| host total | 9 to 11 ms | |
| wire | about 5 ms | 1.3 to 3.1 Mbit/s |
| tablet decode and draw | 16.7 to 17.4 ms (p95 about 21) | hardware decoder |
| laptop to tablet, total | 28 to 31 ms (p95 33 to 37) | |

Record 115 measured a full-screen scroll at 90 Hz without Chrome: 80.7 frames per second, 33.7 ms.

What this means:

1. "Only changed parts" is already done where it costs something on the laptop: the converter skips rows
   GNOME did not mark as changed. A still screen costs about 2 kB per frame; most of it is skipped.
2. H.264 already does both ideas inside the picture. Unchanged blocks are sent as "skip" (a few bits),
   and a scroll is sent as "these blocks moved up by N pixels" (motion vectors) plus the new strip.
   That is why a scroll frame is only about 5 kB.
3. The largest fixed costs are the tablet's hardware decode and draw (about 17 ms) and waiting for GNOME
   to finish a frame. A home-made "changed rectangles" format would have to be decoded and drawn on the
   tablet without the hardware decoder. For small changes (a blinking caret) it could be faster; for a
   scroll, where nearly every row changes, it would be slower and use far more bandwidth than H.264.
4. Saving at most about 1 to 5 ms on the laptop in a 30 ms chain is not worth a new video format.

Verdict: do not build it now. The things that actually made Chrome feel bad were the pointer
(problems 1 and 2) and GNOME being slow to produce frames when hot or under Chrome load (record 115).
If scroll still feels laggy after these fixes, the next things to measure are the tablet decode and draw
time and the 60 vs 90 Hz choice, not the format.

### Test tools (copies in `experiments_and_findings/116_tools/`; run from `~/.local/share/uscreen-research/116/`)

- `vmouse.py`: a virtual absolute mouse (python-evdev uinput, named `uscreen-r116-test-mouse`); the
  whole desktop (3384x1080) maps 1:1. Modes: `probe`, `park X Y secs`, `hover`, `circles` (fast, then
  slow), `scroll`, `all`. It puts the pointer back where it was. It moves the owner's real pointer, so
  it is run only with his OK.
- `vkeys.py`: presses Super+Shift+Right (moves the focused window to the next screen).
- `layout.py`: reads the screen layout from GNOME's DisplayConfig.
- `parkshot.sh WINID LABEL`: focuses a window, takes tablet screenshots with the pointer on and off it.
- `arrowcheck.py`: prints a text map of the pixels that differ between two screenshots.
- `dupcheck.sh WINID`: 6 screenshots during circles and a blob count.
- The tablet's `screencap` does include the pointer overlay, which is what makes these checks possible.

### Not done

- A scroll test on a long page in Chrome: the New Tab page has nothing to scroll, and opening a long page
  is the owner's call.
- The owner has not yet tried `8169905` himself in Chrome.
- From record 115: the auto-tune design pick, the full cargo test suite, the 1920x1200 test (changes his
  layout), and the `loadtest.sh` `set -u` bug.

### How to undo

Back to `d6c5026` (keeps the wiggle fix, loses the pointer-picture fix):

```bash
systemctl --user stop uscreen.service
B=~/.local/share/uscreen-backups/before-install-1622-r116b
cd "$B" && sha256sum -c SHA256SUMS
cp "$B/uscreen" "$B/evdi_helper" "$B/uscreen-menu" "$B/uscreen-pro-gui" ~/.local/bin/
cp "$B/app-debug.apk.host" ~/.local/share/uscreen/app-debug.apk
systemctl --user start uscreen.service   # the tablet reinstalls the older APK by itself
```

Back to `c29c9bb` (before both fixes): the same with
`~/.local/share/uscreen-backups/before-install-1610-r116`. In code: `git revert 8169905 d6c5026`.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/116_cursor_wiggle_and_invisible_pointer.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/116_cursor_wiggle_and_invisible_pointer.md)
