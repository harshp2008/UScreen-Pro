---
title: "115 Tablet lag under load: Chrome, heat, 60 vs 90 Hz, and a GNOME Shell crash"
sidebar:
  order: 76
  label: "115 Tablet lag under load: Chrome, heat, 60 vs 90 Hz, and a "
---

Date: 18 December 2026, 14:58 to 15:18 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, GNOME 46 Wayland, AC power); tablet SM-X616B (Galaxy Tab S9 FE+), Android 14, on USB. Code on
the tablet and laptop: `8525e7a` (branch `fix/decoder-recovery`). No code was changed in this record.
Status: tests stopped early because GNOME Shell crashed (see "Incident").

| Field | Value |
| :-- | :-- |
| **ID** | 115 |
| **Date** | not recorded |
| **Build** | `c29c9bb` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner reported (18 Dec, 14:17 to 14:19 IST)

Scrolling on the tablet lags, and moving the mouse while scrolling lags even more; the same on the
laptop screen does not lag. He asked whether the original UScreen had this too, and gave a free hand
for an hour: try 60 Hz, cool the laptop (he closed Chrome; apps may be opened or closed), research
"copy only what changed", build a load-test app, push the current version to GitHub, and document
everything.

### What was done

1. Pushed `fix/decoder-recovery` (`576bc5a`, `8525e7a`, `942847c` on `948fce0`) to its own remote
   branch at 15:03. Nothing went to `main`.
2. Backed up the config to `~/.local/share/uscreen-backups/config-before-r115-1459.toml` before any
   change. The tablet's `fps` was set to 60 for some runs and is back to 90 now.
   Note: the daemon rewrites and reorders `config.toml` when it starts, so edit the tablet section
   with a section-scoped `sed`, never a fixed line number (one early edit missed for this reason, and
   those runs were relabelled `60hz-nochrome(b)`).
3. Closed Chrome (main process, SIGTERM) at about 15:07, with the owner's permission. It was still
   running in the background: GPU process at 31 % CPU, one renderer at 2.8 GB.
4. Built a load-test harness in `~/.local/share/uscreen-research/115/`:
   - `loadtest.sh LABEL PATTERN MOUSE SECONDS`: plays an mpv `testsrc2` picture full screen on the
     tablet display (patterns `still`, `move`, `scroll`), optionally moves the mouse, then reads
     grabs/s, request-to-ready, grab, convert and end-to-end times from the journal, plus GNOME Shell
     and helper CPU, the hottest thermal zone, package throttle counts and average clock.
   - `mouse.py`: moves the pointer onto the tablet and sweeps it at about 90 Hz from one virtual
     mouse. The first mouse tests used `ydotool` 0.1 without its daemon, which makes a new input
     device on every call; that, not GNOME, caused the "mouse halves the frame rate" result.
   - Known bug: `loadtest.sh` stops under `set -u` when GNOME Shell or the helper is not running.
   - All rows are in `results.tsv`; the 15:14 to 15:15 rows are marked `INVALID-shell-crashed`.


## Result

### Results (20 s runs; grabs/s is frames the laptop captured for the tablet)

| Run | grabs/s | req to ready ms | grab ms | convert ms | E2E p50 ms | max °C |
|---|---|---|---|---|---|---|
| 90 Hz, Chrome open, scroll | 44.4 | 10.9 | 10.2 | 9.6 | 51.6 | 79 |
| 90 Hz, Chrome open, scroll + mouse (ydotool) | 36.5 | 18.9 | 10.0 | 9.6 | 55.1 | 79 |
| 60 Hz, Chrome open, scroll | 44.6 | 12.3 | 7.7 | 7.1 | 48.6 | 79 |
| 60 Hz, Chrome open, helper pinned to P-cores | 21.5 | 46.3 | 8.2 | 7.9 | 53.9 | 79 |
| 60 Hz, Chrome open, helper pinned to E-cores | 27.1 | 73.0 | 13.6 | 10.6 | 76.1 | 78 |
| 60 Hz, Chrome closed, scroll | 58.8 | 6.5 | 3.1 | 2.0 | 33.7 | 83 |
| 60 Hz, Chrome closed, scroll + mouse (mouse.py) | 51.0 | 11.6 | 3.3 | 2.7 | 36.0 | 82 |
| 60 Hz, Chrome closed, still + mouse | 59.1 | 15.0 | 0.1 | 0.8 | 27.2 | 82 |
| 60 Hz, Chrome closed, move | 59.0 | 7.1 | 3.0 | 1.8 | 32.6 | 80 |

Reference, record 107 (17 Dec, cool laptop): 88 grabs/s at 90 Hz, request to ready about 5 ms,
grab 1.7, convert 1.9, end to end about 30 ms.

### Findings

1. The pipeline after capture is fine: 27 to 38 ms end to end with Chrome closed.
2. Load and heat are the main lever. With Chrome running, the frame copy (grab) took 8 to 10 ms and
   the tablet got about 44 frames/s at both 60 and 90 Hz. With Chrome closed it took about 3 ms and
   the tablet got 57 to 59 of 60.
3. 60 Hz alone gave no gain while Chrome was running.
4. Moving the mouse while scrolling costs about 13 % of frames (51 vs 58.8), not half.
5. Pinning the helper to P-cores or E-cores did not help; E-cores were worse.
6. The laptop throttles thermally: about 117,000 package throttle events since boot, temperatures
   77 to 92 °C during tests (102 °C at the crash), cores down to 400 MHz at times.
7. "Copy only what changed" is already in the helper: EVDI gives up to 64 damage rectangles and the
   helper converts only dirty rows (`host/evdi/helper_convert.h`, `helper_events.h`). The remaining
   full-frame cost is GNOME's own CPU copy into the EVDI buffer: mutter logs "Failed to initialize
   accelerated iGPU/dGPU framebuffer sharing: Not hardware accelerated". UScreen cannot change that;
   the levers are fewer pixels, fewer frames or less load.
8. Upstream UScreen uses the same EVDI and mutter path without the zero-copy work (record 107
   baseline about 37 fps and 75 ms), so the lag is inherited, not new.
9. Auto-tune: `uscreen tune` (record 107) tries encoders, quality and bitrate and has `--apply`, but
   it runs only from the command line (`host/src/main.rs`); nothing runs it per device on its own.

### Incident: GNOME Shell crashed at 15:13:33 IST

- 15:13:17: `systemctl --user restart uscreen.service` to switch the tablet to 90 Hz.
- 15:13:21: the virtual display came back with mutter assertions (logical monitor out of range) and
  Adaptive Dock pruned DVI-I-1.
- 15:13:33: the daemon's guard logged "compositor did not answer 3 probes in a row - tripping the
  breaker" and removed the virtual display. The same second GNOME Shell logged an X Window System
  error (BadWindow, request_code 25, from Xwayland) and "GNOME Shell crashed with signal 5".
- The user session ended; the laptop went to the login screen. The Claude desktop app closed.
  `uscreen.service` stopped at 15:14:00 with the session. This is the only shell crash this boot.
- All testing stopped there, per the rule to stop and ask on any GNOME Shell crash.
- Cause, from the previous boot's journal (read 15:30 IST after the owner restarted the laptop):
  1. 15:13:17 the restart unplugged the virtual display; 15:13:21 the new daemon plugged it back in,
     only about 4 s later (the guard's hotplug spacing waited 997 ms).
  2. 15:13:21.08 the display went to DPMS OFF, then GNOME Shell's main loop froze: guard probes
     stalled at 15:13:25 and 15:13:29.
  3. 15:13:31 the kernel logged `evdi: flip_done timed out` and `[CRTC:38] commit wait timed out`:
     mutter had waited the full 10 s for a page flip on the EVDI card that never finished.
  4. 15:13:33.30 the guard removed the display. 25 ms later GNOME Shell got an Xwayland BadWindow
     error (request_code 25, SendEvent) and stopped itself with signal 5 (SIGTRAP, mutter treats
     this X error as fatal). Ubuntu saved `/var/crash/_usr_bin_gnome-shell.1000.crash` (231 MB).
- The same freeze happened at 00:21 IST the night before (helper reconnected about 3.5 s after
  disconnecting, DPMS OFF, probes stalled, `flip_done timed out` at 00:21:08, guard removed the
  display); that time GNOME Shell survived. So the trigger is a quick unplug and re-plug of the
  virtual display, and pulling the display during the freeze is what turned it into a crash.
- Heat (102 °C at the crash) may have made it slower but is not the cause: the freeze is a 10 s
  kernel timeout, not slow work.
- Fix to consider (not made): after a restart, wait until the old display is fully gone and the
  compositor has settled for several seconds before plugging it back in, and do not remove the
  display while a flip is stuck; restart the helper's frame flow instead.

### After the reboot (15:26 to 15:50 IST): guard fix, retests, tuner

The owner rebooted at about 15:27 and logged back in. Because the last run had tripped, the daemon
started in safe mode (no tablet display) until `uscreen reset-guard`.

Code change, commit `c29c9bb` on `perf/r115-tablet-lag` (`host/src/daemon/guard/`):

1. `REPLUG_MIN_GAP` = 8 s: after the display is removed, the next add waits 8 s (the general
   hotplug gap stays 3 s). The removal time is saved in the guard state file (`down_unix`, a new
   field that old files load as 0), so a daemon restart keeps the gap. Before, a restart started
   with an empty limiter and re-plugged after about 3 s.
2. After a trip the watchdog keeps probing and removes the display only after 2 prompt answers
   (under 500 ms) in a row, at most 20 s (`TRIP_DEFER_MAX`). `Guard::tripped()` also records the
   removal so the 8 s gap applies after a trip too.
3. Tests: 2 new (`replug_waits_the_gap_after_a_removal`, `recovery_needs_prompt_answers_in_a_row`),
   the end-to-end frozen-compositor test now expects the trip 29 to 40 s after the freeze.
   `cargo test --release guard::`: 14 passed, 1 ignored (live).

Install: backup `~/.local/share/uscreen-backups/before-install-1535-r115` (8525e7a binaries, host
APK, config, guard state, systemd units; SHA256SUMS). `make update` installed `c29c9bb`; the daemon
updated the tablet app itself. `uscreen reset-guard`, restart at 15:40: display up, no freeze.

Restart test at 15:41:46 (the step that crashed GNOME): the old daemon logged "spacing out display
hotplugs - waiting 5992ms", the new one "waiting 5802ms"; the display came back at 15:42:03 with
DPMS ON straight away (no DPMS OFF), 0 `flip_done` timeouts, same GNOME Shell process.
Drawback: after a restart the tablet's picture now takes about 8 to 16 s to return instead of 4.

90 Hz, Chrome closed, `c29c9bb`:

| Run | grabs/s | req to ready ms | grab ms | convert ms | E2E p50 ms | avg MHz |
|---|---|---|---|---|---|---|
| scroll | 80.7 | 4.4 | 3.9 | 3.2 | 33.7 | 1986 |
| scroll + mouse | 50.6 | 17.5 | 9.6 | 10.6 | 78.8 | 1076 |
| scroll + mouse, repeat | 85.9 | 5.5 | 2.4 | 2.2 | 31.5 | 1849 |
| move | 71.4 | 8.6 | 3.1 | 2.1 | 31.5 | 1994 |

The one bad run had the CPU averaging 1076 MHz; the repeat at 1849 MHz was the best run of the day.
So with Chrome closed 90 Hz is close to record 107 (88 grabs/s, 30 ms), and the rest is CPU clock.

`uscreen tune --secs 8` (not applied), 15:45 to 15:49:

| Setting | fps | lag p50 ms | p95 ms |
|---|---|---|---|
| h264_vaapi q24 (current) | 77.5 | 30.9 | 38.8 |
| hevc_vaapi q24 | 74.4 | 96.6 | 117.3 |
| hevc_vaapi 10-bit | skipped: 8-bit only in UScreen Pro | | |
| h264_vaapi q18 | 75.8 | 30.6 | 40.2 |
| h264_vaapi q21 | 81.2 | 33.1 | 45.4 |
| h264_vaapi q27 | 75.5 | 33.1 | 44.4 |

Bitrate ceilings were skipped (h264_vaapi runs at constant quality). Winner: the current setting.

### Encoder limits (from the code and today's runs)

- `h264_vaapi` (Intel/AMD): the only zero-copy path; the helper encodes straight from the EVDI
  buffers (`helper_encodes`). 8-bit only. Best here: about 31 ms.
- `hevc_vaapi`: goes through ffmpeg with extra copies; about 3 times the lag here (97 ms). 8-bit
  only in UScreen Pro.
- `h264_nvenc` / `hevc_nvenc` (NVIDIA): ffmpeg path, not zero-copy; 10-bit only with hevc_nvenc.
  Not testable on this laptop (no NVIDIA GPU).
- `libx264` (software): left out by default; at 2560x1600 it loads the CPU enough to make the
  desktop stutter. Fallback only when no hardware encoder exists.
- On every encoder, GNOME's own full-frame CPU copy into EVDI comes first and cannot be avoided.

### Not done

- Chrome reopened as the real-world reference.
- Lower resolution (1920x1200): changes the tablet's desktop layout, so it waits for the owner.
  `--stream-scale 2` would not help the main cost, because GNOME still copies the full frame.
- Making the tuner run on its own per device (design choice for the owner).
- Research into mutter copy-mode options.

### How to undo

- Config: `cp ~/.local/share/uscreen-backups/config-before-r115-1459.toml ~/.config/uscreen/config.toml`
  (only the order of tablet sections differs today).
- Installed build backups from record 114: `~/.local/share/uscreen-backups/before-install-1346-r114/`.
- The pushed branches can be deleted with `git push origin --delete fix/decoder-recovery` and
  `git push origin --delete perf/r115-tablet-lag`.
- Guard fix: copy the four binaries from `before-install-1535-r115` back to `~/.local/bin/` and
  restart `uscreen.service`, or revert commit `c29c9bb`.
- Chrome: reopen it normally.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/115_tablet_lag_load_and_heat.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/115_tablet_lag_load_and_heat.md)
