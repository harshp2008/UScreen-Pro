---
title: "125 Why GNOME's virtual screen gave fewer than 60 frames a second, and whether 90 is possible"
sidebar:
  order: 85
  label: "125 Why GNOME's virtual screen gave fewer than 60 frames a s"
---

Date: 18 December 2026, about 20:00 to 20:20 IST (exact start time of each run wasn't logged).
Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7 155H, 23.4 GB RAM, GNOME 46.2 Wayland,
Ubuntu 24.04; packages libmutter-14-0 and mutter-common 46.2-1ubuntu0.24.04.18, gnome-shell
46.0-0ubuntu6~24.04.18). Laptop panel eDP-1 1920x1080 at 60 Hz, scale 1. Tablet SM-X616B
(2560x1600, 90 Hz) as UScreen's EVDI screen DVI-I-1 at 1472x920, scale 1. Installed UScreen build:
686a829 on laptop and tablet (record 124). gnome-shell was PID 6613 before and after every run.

| Field | Value |
| :-- | :-- |
| **ID** | 125 |
| **Date** | not recorded |
| **Build** | `686a829` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/125_tools/`; not published. |

## What was tested

**Nothing in UScreen was changed for this record.** It is research only: reading GNOME's code and
running a separate test script that makes a temporary virtual screen and removes it again.

**This record corrects record 124.** Record 124 said "60 Hz is the ceiling" for GNOME's virtual
screen. That was wrong: the 60 came from the test script, which asked GNOME for at most 60 frames a
second. GNOME 46 builds the virtual screen at whatever rate the app asks for, and it made 90 Hz and
120 Hz screens in the runs below.

### Questions (Harsh, 18 Dec)

1. Why does it top out at 60 Hz, and why does the tablet report 90 fps?
2. Which version runs now, and which is proposed?
3. Does a future GNOME version unlock more than 60?
4. Why didn't the test reach 60, and can it?

### Answers in short

- **The 60 was the test's own request,** not a GNOME limit. GNOME 46 makes the virtual screen's
  refresh rate equal to the highest frame rate the app asks for (any value from 1 to 1000).
- **The tablet shows 90 fps because UScreen today uses EVDI,** a different kind of virtual screen
  that runs at 90 Hz. The GNOME virtual screen isn't used by UScreen yet; it was only tested.
- **Running now:** build 686a829 (memory watchdog build, record 124), same on laptop and tablet.
  **Proposed:** nothing to install. A native GNOME backend for UScreen is still a plan (record 122),
  not built.
- **Why it fell short:** GNOME drops a frame whenever it arrives even a little earlier than
  1/rate after the previous one, and then waits a whole extra paint before sending the next one.
  With the screen's paint clock running at the same rate as that limit, about one frame in three
  is dropped, so asking for 60 gives about 40, asking for 90 gives about 60. A hot, throttling CPU
  and a heavy test picture made it a bit worse.
- **Is 60 reachable on GNOME 46?** Yes, by asking for 90: that gave 59.7 fps with a 1280x800
  moving picture and 73.3 fps with a small one. Asking for 120 gave 72.6 fps.
- **GNOME 50 (Ubuntu 26.04):** adds explicit screen modes with their own refresh rate, and lets
  the frame receiver drive the virtual screen's paint clock. Both should help; neither was tested
  here, because this laptop runs GNOME 46.

### Where the refresh rate comes from (code)

Source: mutter 46.2 and mutter 50.7 (newest 50.x tag), shallow clones from gitlab.gnome.org in
`~/.local/share/uscreen-research/125/src/` on the laptop.

**GNOME 46.2**
- `src/backends/meta-screen-cast-virtual-stream-src.c`, `create_virtual_monitor()`: the virtual
  monitor's single mode gets `refresh_rate = video_format->max_framerate` (the highest frame rate
  the receiving app agreed to). `ensure_virtual_monitor()` only changes the mode when the size
  changes.
- `src/backends/meta-screen-cast-stream-src.c`: the stream offers `DEFAULT_FRAME_RATE` 60/1,
  `MIN_FRAME_RATE` 1/1, `MAX_FRAME_RATE` 1000/1 as a range (lines 56 to 58). So 60 is only the
  default; an app that asks for 90 gets a 90 Hz screen.

**GNOME 50.7**
- Same rule when no modes are given: `create_mode_info()` in
  `meta-screen-cast-virtual-stream-src.c` uses `max_framerate` as the refresh rate.
- New `RecordVirtual` property `modes` (array of dictionaries): each has `size` (required),
  `refresh-rate` (double, optional, default 60.0, no upper check found) and `is-preferred` (exactly
  one). Documented in `data/dbus-interfaces/org.gnome.Mutter.ScreenCast.xml`, parsed in
  `meta-screen-cast-session.c` `create_mode_infos()`. With modes, the stream's highest offered
  frame rate is capped at the chosen mode's refresh rate (`meta-screen-cast-stream-src.c`, the
  `spec->frame_rate` branch near line 1580).
- New `MetaScreenCastFrameClockDriver` in `meta-screen-cast-virtual-stream-src.c`: when the
  receiver drives the PipeWire graph, a paint is started when the receiver asks for a frame
  (`meta_screen_cast_stream_src_request_process()` then `pw_stream_trigger_process()`, then
  `on_stream_process()` dispatches the frame clock). In 46 the virtual screen paints on its own
  clock instead.

### Why fewer frames than asked for (code)

**Correction, record 126:** the frame times measured there show the main loss is not the "too early" skip described below. Every frame takes the full refresh interval plus about 4 to 8 ms of paint time, and gaps shorter than the interval (the ones the check drops) are rare. Point 1 below (the fake paint clock) is the likely main cause; points 2 and 3 are real code but play a smaller part. The numbers in the Runs section stand.

1. **The virtual screen's paint clock is fake.** A virtual screen has no real display. After each
   paint, mutter 46.2 does a "fake swap": `meta_stage_view_perform_fake_swap()` in
   `src/backends/meta-stage-view.c` reports the frame as shown at `g_get_monotonic_time()`, the
   moment the paint finished, via an idle callback. The frame clock
   (`clutter/clutter/clutter-frame-clock.c`, `calculate_next_update_time_us()`) plans the next paint
   from that time plus one refresh interval minus its render-time estimate. Paint length varies, so
   the time between paints varies by a millisecond or two around the interval.
2. **The screen-cast limit is strict.** `meta_screen_cast_stream_src_maybe_record_frame_with_timestamp()`
   in `meta-screen-cast-stream-src.c` (around lines 809 to 826 in 46.2) skips a frame if less than
   exactly 1/max_framerate has passed since the last sent frame ("Skipped recording frame ... too
   early"). The time stamp is taken at paint time with `g_get_monotonic_time()` (line 758).
3. **A skipped frame costs a whole extra paint.** After a skip, `maybe_schedule_follow_up_frame()`
   sets a timer with `g_timeout_add(us2ms(...))` (whole milliseconds, rounded down), and the
   follow-up (`meta_screen_cast_virtual_stream_record_follow_up()`) only queues a 1x1 redraw, which
   waits for the next frame-clock paint. So the gap becomes one interval plus part of another:
   18 to 25 ms at 60, and 31 to 36 ms when a second paint is also missed.

Because the screen's own refresh rate equals the limit (point 1 of the previous section), roughly
every other paint lands a little early and some of those are dropped. The measured ratio of sent to
asked-for frames was 0.70 (60), 0.66 (90) and 0.61 (120). GNOME 50.7 keeps the same strict check
(around lines 1439 to 1456) but queues the follow-up through `meta_screen_cast_stream_src_queue_follow_up()`
and keeps the damage, and with the new driver the receiver can pace the paints, which should avoid
most early frames. That is untested.

### Runs

Test script: `125_tools/probe2.py W H MAX_FPS SECS [dmabuf]` (screen-cast session only,
`RecordVirtual` with the cursor drawn into frames, frames through GStreamer `pipewiresrc`, shared
memory). Phases: idle, 3 s for mpv to start, then a moving test picture full-screen on the virtual
screen (`mpv --fs --fs-screen-name=Meta-0 av://lavfi:testsrc2=size=1280x800:rate=120`).
`125_tools/probe2_small.py` is the same with a 320x200 picture at 240 frames a second, to make the
picture cheaper. Each run made a 1472x920 virtual screen and removed it at the end. "Throttle
events" is the CPU package thermal-throttle counter's change during the 10 s video phase.

| Asked for (max fps) | Picture | Screen GNOME made | Frames a second sent | Gaps between frames (count) | Throttle events / 10 s |
|---|---|---|---|---|---|
| 60 | 1280x800 | user@example.com | 42.2 (gnome-shell CPU 35.1 %; idle 0.7) | 15.5-18 ms: 90, 18-25: 204, 25-31: 60, 31-36: 61 | +79 |
| 90 | 1280x800 | user@example.com | 59.7 | 10-13: 90, 13-15.5: 106, 15.5-18: 241, 18-25: 152 | +102 |
| 120 | 1280x800 | user@example.com | 72.6 | not kept | not kept |
| 60 | 320x200 | user@example.com | 52.0 | 15.5-18: 196, 18-25: 320 | +110 |
| 90 | 320x200 | user@example.com | 73.3 | 10-13: 416, 13-15.5: 212 | +27 |

No gnome-shell crash, no change to the EVDI tablet screen, which kept running during all runs.

**What the numbers show**
- Asking for 60 never gave 60. The gaps pile up at 18 to 25 ms (one skipped paint) and 31 to 36 ms
  (two), as the code predicts; a steady 60 would be all 15.5 to 18 ms.
- Asking for 90 gave about 60 with the big picture and 73 with the small one.
- A cheaper picture helps (42 to 52 at 60, 60 to 73 at 90), so part of the shortfall is how long
  each paint takes on this CPU, which was throttling from heat throughout.
- The record 124 pointer test (40 to 47 fps asked for 60) fits the same pattern.

### What this means for UScreen

- A native GNOME backend on GNOME 46 should ask for about 1.5 times the frame rate it wants (90 to
  get about 60, 120 or more to get closer to 90), or accept less than the tablet's 90 Hz. Asking
  for more makes GNOME paint the virtual screen more often, which costs CPU.
- On GNOME 50 the backend should use `modes` with an explicit `refresh-rate` and let the receiver
  drive the paint clock. This needs a test on a GNOME 50 machine before any choice.
- EVDI stays the working path today: 86.7 to 90 fps on the tablet with build 686a829.

### Not checked

- GNOME 50 behaviour (no GNOME 50 machine here).
- DMA-BUF frames at 90 or 120.
- The time from a change on screen to the frame reaching the tablet (needs a real backend).
- Why the idle phase still sends a few frames.

### Bugs found

None in UScreen. Record 124's "60 Hz is the ceiling" line was wrong and now carries a correction.

### Undo

Nothing to undo on the laptop: the test scripts leave no virtual screen behind and changed no
setting. This record adds docs and test scripts only.


## Result

not recorded as a separate section; see What was tested.

## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/125_gnome_virtual_screen_refresh_rate_and_frame_pacing.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/125_gnome_virtual_screen_refresh_rate_and_frame_pacing.md)
