---
title: "126 Asking GNOME's virtual screen for more frames than needed, then sending 90"
sidebar:
  order: 86
  label: "126 Asking GNOME's virtual screen for more frames than neede"
---

Date: 18 December 2026, 21:08 to 21:15 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, 23.4 GB RAM, GNOME 46.2 Wayland, Ubuntu 24.04, mutter 46.2-1ubuntu0.24.04.18). Laptop panel
eDP-1 1920x1080 at 60 Hz, scale 1. Tablet SM-X616B (2560x1600, 90 Hz) as UScreen's EVDI screen
DVI-I-1 at 1472x920, scale 1. Installed UScreen build: 686a829 on laptop and tablet. gnome-shell
was PID 6613 before and after every run. CPU package temperature was 75 to 98 °C at the start of
runs and 74 to 87 °C at the end; the throttle counter rose by 0 to 4 per 10 s phase (much less
than in record 125's runs, +27 to +110).

| Field | Value |
| :-- | :-- |
| **ID** | 126 |
| **Date** | not recorded |
| **Build** | `686a829` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/126_tools/`; not published. |

## What was tested

**Asked by Harsh (18 Dec, 21:06 IST):** "Test option 1": ask GNOME for more frames a second than
we want and drop the extras on our side.

**Nothing in UScreen was changed.** The test script makes a temporary virtual screen, measures it
and removes it. UScreen's EVDI tablet screen kept running the whole time. The only thing he could
see was a 15 s test picture on the tablet during the EVDI comparison (twice, 21:13 and 21:14).

### Answer in short

- **Yes, it works.** Asking GNOME for 240 frames a second and sending the newest frame every
  1/90 s gave 87.3 to 88.7 frames a second at 90 (shared memory and GPU memory), against EVDI's
  89.3 on the same moving picture.
- **It roughly matches EVDI, it doesn't beat it on frame rate.** It may beat it on CPU and on the
  time from a change to a frame: with GPU-memory frames at 240, gnome-shell used 20.3 % of a core
  with the picture moving (EVDI: 25.1 %), and a pointer move reached the receiver in 2.1 ms
  (median), 3.9 ms (p95). EVDI's own log puts its comparable steps at about 6 ms or more.
- **This changes the explanation in record 125.** The main loss isn't the "too early" frame skip.
  GNOME's virtual screen paints one full refresh interval plus about 4 to 8 ms per frame, so it
  runs at about two thirds of its refresh rate or less. Asking for a high rate makes the interval
  small enough that the screen paints often enough for 90.

### How

`126_tools/probe3.py W H ASK SECS [dmabuf]`:
1. A Mutter RemoteDesktop session plus a linked ScreenCast session. `RecordVirtual` with the
   cursor drawn into frames makes a 1472x920 virtual screen. GNOME sets its refresh rate to ASK
   (record 125).
2. Frames come over PipeWire into GStreamer (`pipewiresrc`, `max-framerate=ASK/1`), in shared
   memory or GPU memory (DMA-BUF). Each frame's arrival time is recorded.
3. Pointer phase, 10 s: nothing moves on the virtual screen except the pointer, moved 120 times a
   second with `NotifyPointerMotionAbsolute`. "Move to frame" is the time from each move to the
   next frame that arrives.
4. Video phase, 10 s: `mpv` plays a 1280x800, 120 fps test picture full screen on the virtual
   screen.
5. "Paced to 90" replays the arrival times through a pretend 90 Hz sender: every 1/90 s it sends
   the newest frame it has, or repeats the last one. "Repeats" counts ticks with nothing new, and
   "wait" is how old the sent frame was at its tick. No frames were actually encoded or sent to
   the tablet.

`126_tools/evdi_video.sh`: the same mpv picture full screen on DVI-I-1 (the real tablet screen)
for 15 s, with gnome-shell CPU, plus UScreen's own frame and latency log lines for that time.

Run order: ask 90, 120, 144 and 240 in shared memory, then 90, 120 and 144 in GPU memory, 20 s
rest between runs (`126_tools/runall.sh`, 21:08 to 21:12); then 240 in GPU memory (21:13).
"Uncapped" wasn't run: asking 1000 would have GNOME paint the virtual screen as fast as it can,
and 240 already reached about 88 of 90.


## Result

### Results, moving picture

| Ask | Frames | Received fps | Gap median / p95 (ms) | Paced to 90: fps, repeats in 10 s | Sender wait median / p95 (ms) | gnome-shell CPU |
|---|---|---|---|---|---|---|
| 90 | shared memory | 58.8 | 16.6 / 23.4 | 58.8, 312 | 5.1 / 10.2 | 30.5 % |
| 120 | shared memory | 78.5 | 13.0 / 17.6 | 75.3, 147 | 5.7 / 10.8 | 28.8 % |
| 144 | shared memory | 88.5 | 11.6 / 15.5 | 81.6, 84 | 4.4 / 9.3 | 30.3 % |
| 240 | shared memory | 118.1 | 8.4 / 11.0 | 87.8, 22 | 4.2 / 8.4 | 31.8 % |
| 90 | GPU memory | 63.1 | 15.1 / 21.6 | 63.1, 269 | 5.5 / 10.6 | 22.5 % |
| 120 | GPU memory | 68.4 | 15.8 / 18.1 | 67.1, 229 | 5.4 / 10.2 | 22.3 % |
| 144 | GPU memory | 107.7 | 8.4 / 14.8 | 85.1, 49 | 4.4 / 9.9 | 20.0 % |
| 240 | GPU memory | 118.5 | 8.3 / 11.2 | **88.7, 13** | 3.5 / 8.9 | **20.3 %** |

### Results, pointer only

| Ask | Frames | Received fps | Paced to 90 | Move to frame median / p95 (ms) | gnome-shell CPU |
|---|---|---|---|---|---|
| 90 | shared memory | 57.8 | 57.8 | 8.4 / 19.8 | 33.0 % |
| 120 | shared memory | 73.8 | 72.0 | 6.5 / 14.9 | 33.4 % |
| 144 | shared memory | 82.0 | 77.9 | 7.6 / 11.5 | 35.0 % |
| 240 | shared memory | 117.7 | 87.3 | 7.0 / 9.4 | 38.2 % |
| 90 | GPU memory | 58.0 | 58.0 | 8.0 / 16.1 | 29.9 % |
| 120 | GPU memory | 65.6 | 64.4 | 4.5 / 11.9 | 25.9 % |
| 144 | GPU memory | 111.7 | 86.4 | 1.7 / 9.5 | 27.6 % |
| 240 | GPU memory | 116.9 | **87.9** | **2.1 / 3.9** | 27.6 % |

Every run had one or two long gaps of 70 to 115 ms (the "max" column in the raw log). EVDI shows
similar spikes in its own latency log (max 63 to 121 ms), so this is likely a GNOME-wide pause, not
the virtual screen. Not looked into here.

### EVDI on the same picture (today's setup)

| What | Value |
|---|---|
| Frames to the tablet | 440 to 447 per 5 s, about 88 to 89.4 fps |
| Time from screen change to tablet display (UScreen's own "TRUE E2E") | 21.3 to 21.9 ms median, 25.9 to 31.9 ms p95 |
| Host steps before encode (median): request to ready, grab, convert | 4.4 to 9.0 ms, 1.1 ms, 0.6 to 0.8 ms |
| gnome-shell CPU, idle tablet / picture moving | 13.6 % / 25.1 % |

The virtual-screen runs had EVDI running beside them with a still tablet desktop, so their
gnome-shell CPU includes EVDI's idle share (about 13.6 % in the measurement before the EVDI video
run). The two kinds of number aren't strictly comparable: the virtual runs stop at "frame
received on the laptop", while EVDI's E2E goes all the way to the tablet's screen.

### What this shows

1. **Asking 240 and pacing to 90 gets 88 to 89 of 90,** about the same as EVDI.
2. **GPU-memory frames are the better choice at 240:** fewer repeats, lower CPU, and much less
   delay from a pointer move. At 120 GPU memory was oddly slower than shared memory (68 against 78
   fps), so the gain only shows at a high ask.
3. **Cost:** asking for more makes GNOME paint the virtual screen more often (about 118 times a
   second at 240) even though only 90 are sent. With GPU memory that still came out below EVDI's
   CPU here, but that was one run each on a warm laptop.
4. **How the frames stretch (corrects record 125):** the median gap is the refresh interval plus
   4 to 8 ms at every rate (90: 11.1 + 5.5; 120: 8.3 + 4.7; 144: 6.9 + 4.7; 240: 4.2 + 4.2, shared
   memory). Gaps below the interval, which the "too early" check would drop, are rare. This fits
   the next paint being planned a full interval after the last paint finished, because a virtual
   screen's frame is marked as shown when its paint ends (`meta_stage_view_perform_fake_swap()`,
   record 125). The exact frame-clock path that gives "interval plus paint time" wasn't traced.
5. **Option 2 from the earlier message (a GNOME patch that lets slightly early frames through)
   probably wouldn't help much,** because few frames are early. A patch would have to change how
   the virtual screen's paints are timed.

### What this means for UScreen

A native GNOME backend on GNOME 46 could ask for 240 frames a second in GPU memory and send the
newest frame on a 90 Hz timer. On this test that matched EVDI's frame rate with less gnome-shell
CPU and a shorter wait from a change to a frame. Before choosing it, it still needs the real path
measured end to end (encode, send, tablet display), a longer run for heat and battery, and the
case where nothing moves (how few frames GNOME sends when the screen is still). The native backend
is still a plan (record 122); nothing was built.

### Not checked

- End-to-end time to the tablet's screen with a virtual screen (needs a real backend).
- Asking 1000 (uncapped).
- GNOME 50.
- Battery use; longer runs than 10 s.

### Bugs found

None in UScreen. Record 125's cause for the shortfall is corrected (point 4 above); its numbers
stand.

### Undo

Nothing to undo: the scripts leave no virtual screen and change no setting. This record adds docs
and test scripts only.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/126_gnome_virtual_screen_ask_for_more_frames.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/126_gnome_virtual_screen_ask_for_more_frames.md)
