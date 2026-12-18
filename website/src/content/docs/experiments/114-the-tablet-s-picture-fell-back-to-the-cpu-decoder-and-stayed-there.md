---
title: "114 The tablet's picture fell back to the CPU decoder and stayed there"
sidebar:
  order: 75
  label: "114 The tablet's picture fell back to the CPU decoder and st"
---

Date: 18 December 2026, 11:29 to 12:50 IST. Machine: Main laptop (HP Laptop 15, GNOME 46 Wayland);
tablet SM-X616B (Galaxy Tab S9 FE+, Exynos 1380), Android 14. Code on the tablet and laptop at the
time: `d2b5ac9` (record 113). New branch `fix/decoder-recovery` off `feat/handover-switch-notice`
(`948fce0`), not pushed. Status: built and unit-tested on the laptop, NOT installed anywhere yet.

| Field | Value |
| :-- | :-- |
| **ID** | 114 |
| **Date** | not recorded |
| **Build** | `d2b5ac9`, `576bc5a`, `8525e7a` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner reported (18 Dec, 12:06 to 12:30 IST)

The tablet's picture lagged behind the mouse and scrolling, sometimes by about 2 s, and a hover
highlight went away half a second late. He asked why the tablet was decoding on the CPU when it has a
video chip, and whether this would happen often.

### What was measured (logs kept in `~/.local/share/uscreen-research/107/zc/r114/prereboot/`)

- The hardware decoder (`c2.exynos.h264.decoder`) slowed over the morning, from the app's own 5 s
  "on-device split" lines: 23.7 ms per frame at 09:40, 24.9 ms at 11:00, 25.9 ms at 11:20.
- 11:29:38: `Decoder stuck for 200ms — resetting codec`: the decoder gave no input buffer for 10
  tries of 20 ms. The app rebuilt the decoder but kept the same connection.
- The rebuilt decoder then got 167 frames and showed none in 1.5 s, which the app counts as an
  output stall. A second round at 11:29:42, and at 11:29:43 the app moved to Android's software
  decoder `c2.android.avc.decoder`.
- On software: 66 to 77 ms per frame, so the picture ran several frames behind and the laptop's
  stream server dropped frames ("Resumed at IDR after dropping 178 frames", about 2 s).
- The app never moves back up: `decoderTier` only ever goes down for the life of the process, and
  nothing on screen said the picture was on the slower decoder.
- Restarting only the app at 12:11 did not help: the hardware decoder answered with error 0xc
  (`C2_NO_MEMORY`), stalled, and the app fell back to software again. So the chip's service was in
  a bad state, not only the app.
- The app does release its decoders: ResourceManager reported "remained hw codec count 0" 8 times.
- The tablet's Exynos decoder instance numbers had reached #964 over the media service's 34 hours of
  uptime (about 28 decoders built an hour, most from reconnects and handovers). A slow leak inside
  Samsung's decoder service would fit the creeping decode time and the out-of-memory error, but
  proving it needs root, so it stays a guess.
- The laptop's journal had no freezes of its own in the 36 hours before 11:45; the separate lag on
  the laptop's own screen was gnome-shell stalling (probe 1008 to 1271 ms) with Chrome at 100% and
  3.9 GB of swap, unrelated to this.

### Why it fell back (two app bugs and one laptop gap)

1. **The "stuck" reset left the new decoder without its setup info.** A decoder needs the stream's
   setup info (SPS/PPS) and a full frame (keyframe) before it can show anything. The laptop sends
   the setup info only when the tablet connects. The stuck path rebuilt the decoder on the same
   connection, so the new decoder only got follow-on frames, showed nothing, and that silence was
   counted as the chip failing. Two of those moved the app down the ladder.
2. **Software was a one-way door.** Once on software the app stayed there until it was closed.
3. **On the laptop, a reconnect waited for the next scheduled keyframe.** In the zero-copy mode the
   evdi helper does the encoding, and the "send a keyframe now" request the stream server raises on
   every new client was read only by the older in-process encoder. A reconnecting tablet waited up to
   a second at full rate (the keyframe interval is one second of frames), and a tablet that fell
   behind waited for the next one too.

### What Harsh chose (18 Dec, 12:30 IST)

Fixes 1 and 2 on a new branch, and as much logging as possible so the next time it happens it can be
diagnosed. No root on the tablet. Fix 3 (keep one decoder across reconnects) is left for later.
Nothing is installed until he has tried it.


## Result

### The change (branch `fix/decoder-recovery`)



### Fix 1: a rebuilt decoder always gets setup info and a keyframe

- `VideoReceiver.kt`: the stuck path now also closes the connection, so the laptop sends the setup
  info and a keyframe to the new decoder. A decoder's silence counts as a stall only after it has had
  setup info (from a config packet, from SPS/PPS inside a frame, or from showing a frame). A decoder
  fed 30 frames over 3 s with no setup info reconnects without counting a stall (`no_setup_info` in
  the log). Three stuck resets within 20 s still count as one stall, so a chip that really keeps
  refusing input still moves down.
- `hasParameterSets()` (new, unit-tested) looks for H.264 NAL type 7 or HEVC types 32 to 34 in the
  first 256 bytes of a frame.
- Laptop, `host/evdi/helper_signals.h`, `evdi_helper.c`, `helper_writer.h`: the helper takes
  `SIGWINCH` as "send a keyframe now" (sets `g_enc_force_idr` and marks the whole screen changed).
  SIGWINCH was picked because its default action is to be ignored, so a newer daemon can never kill
  an older helper with it.
- `host/src/capture/supervisor.rs`: when the helper encodes, the supervisor checks the stream
  server's keyframe request every 15 ms and passes it on with SIGWINCH. Its 1 s helper health check
  is now an interval rather than a sleep made afresh each time round, which the 15 ms check would
  otherwise never let finish.
- `host/src/net/stream.rs`: a tablet that falls behind now asks for a keyframe at once instead of
  waiting for the next scheduled one.

### Fix 2: never stay stuck on the CPU

- Every move down the ladder goes through `stepDown()`. Reaching software starts a clock: after
  30 s the app tries the hardware decoder again (reconnecting, so it starts from setup info and a
  keyframe). If the try fails, it goes straight back to software and the wait doubles: 30 s, 60 s,
  2 min, 4 min, 8 min, then every 10 min. Thirty frames shown on hardware count as success, which
  resets the wait to 30 s.
- While on software, a small note at the bottom of the screen says "Slower picture: the video chip
  stopped, trying it again". It takes no touches and goes away by itself once the chip works again.

### Logging

- Tablet: `Android/data/<app id>/files/diag/decoder.log`, also in logcat under the tag
  `UScreenDecoder`. Rolls over at 1 MB and keeps three old copies, so at most about 4 MB.
  Copy it off with `adb pull /sdcard/Android/data/<app id>/files/diag/`, no root needed.
- Events: `app_start` (boot number, decoders built since boot, uptime, free memory), `create` (name,
  codec, size, fps, tier, reason, count this run and since boot), `release` (reason, lifetime, frames
  shown), `configure_failed` and `codec_error` (error code in decimal and hex, vendor text, transient
  and recoverable flags), `stuck`, `stall`, `no_setup_info`, `tier`, `hw_retry`, `hw_retry_failed`,
  `hw_back`, `disconnect` (once per outage, with the cause), `reconnect` (packet problems, laptop
  shutting down), `live` (picture back after failed tries).
- Every 5 s, tablet only: decode average, 95th percentile and maximum, display time, frame count.
- Every 60 s: a `summary` line with tier, decode average for the minute, decoders built, released,
  resets, stalls and stuck counts, decoders built since boot, device uptime, free memory and the
  thermal status, and the time to the next hardware try when on software.
- The decoders-since-boot count survives app restarts (kept with the boot number), which is the
  number to watch for the suspected Samsung leak.
- Every event except the 5 s statistics is also sent to the laptop as `{"type":"decoder_event"}` and
  written to the daemon's journal as `tablet decoder: <event> <detail>` (control characters removed,
  cut to 40 and 400 characters).
- Laptop journal, new lines: `Video client attached (#N since the daemon started)`, `First keyframe
  sent to client #N after X ms (Y frames skipped)`, `Resumed at IDR after dropping N frames (X ms)`,
  `Client lagged N frames, asking for a keyframe`, `Keyframe requested from the helper`, and the
  helper's own `keyframe requested by the daemon`.

### Test switch (no root)

`adb shell setprop debug.uscreen.fake_hw <mode>` makes the hardware decoder pretend to fail; the
app reads it each time it builds a decoder. Only adb's shell can set a `debug.*` property, so no
user hits it by accident. Clear it with `adb shell setprop debug.uscreen.fake_hw ""`.

- `stall`: hardware frames are decoded but never shown, so the real output-stall path runs.
- `stuck`: the hardware decoder never frees an input buffer, so the real stuck path runs.
- `refuse`: the hardware decoder refuses to start.

### Tests (18 Dec, 12:38 to 12:45 IST)

- Laptop: `cargo build` clean; `cargo test` 256 passed, 0 failed, 2 ignored (one new test: a
  `decoder_event` message parses, with or without detail, and an unknown type still fails).
- Helper: builds with and without the encoder (`-DUSCREEN_NO_HELPER_ENCODE`), no warnings with
  `-Wall`.
- Tablet app: `./gradlew testDebugUnitTest assembleDebug` with JDK 21, 71 passed, 0 failed (66
  before; five new tests for `hasParameterSets`). Gradle 8.11 fails under the default JDK 25 with a
  bare "192.0.2.10" error, so JDK 21 must be named.

### After the tablet restart (18 Dec, 12:50 to 12:52 IST, build d2b5ac9, before this fix)

Harsh restarted the tablet (boot #155). Logcat kept in `r114/postreboot_logcat1.txt`.

- 12:50:15 tier 0 (`c2.exynos.h264.decoder` with low-latency hints) refused at start: codec error
  1100, not transient, not recoverable. This was a fresh boot, so a leak can't explain it.
- Tier 1 (same chip, no hints) then ran at 21 to 29 ms a frame.
- 12:51:09 and 12:51:14 two "stuck" resets with no reconnect; each rebuilt decoder took 158 to 166
  frames and showed none, so at 12:51:16 the app moved to software (`c2.android.avc.decoder`) and
  stayed at 66 to 120 ms a frame. The laptop measured encode to display p50 239 ms, then 374 ms,
  with 32 then 44 frames in flight (12:54).
- So the fallback came about a minute after connecting, by the bug-A path above. It is not only a
  long-term slowdown.
- The 104 fps on the overlay: the counter is decoder outputs per second (`VideoReceiver`
  `frameCounter`). The laptop sends about 90 (448 access units per 5 s). A decoder that is behind
  releases a burst to catch up, so a second can count over 90. No extra frames are sent.

### Install (18 Dec, 13:46 to 13:58 IST, Harsh said yes at 13:45)

- Backup first: `~/.local/share/uscreen-backups/before-install-1346-r114/` (the four laptop
  programs, the host APK, the tablet APK pulled with adb, `config.toml`, `uscreen.service` and its
  drop-in, `SHA256SUMS`). All of it was build d2b5ac9.
- `make update` in the worktree (13:46 to 13:49): the service restarted and the daemon updated the
  tablet app itself; build step 7 reported desktop app, daemon and tablet all on 576bc5a.
- First real result: tier 0 still refused (error 1100), tier 1 at 14.6 to 16.4 ms a frame (5 s
  averages, p95 18 to 20 ms).

### Test-switch runs on the tablet (18 Dec, 13:50 to 14:05 IST)

Each run: `adb shell setprop debug.uscreen.fake_hw <mode>`, then `am force-stop` and
`am start -n com.uscreen/.MainActivity --ei video_port 8890 --ei input_port 8891` (the daemon does
not reopen an app that was closed, record 111), then the switch cleared.

1. stuck, build 576bc5a (13:52): each stuck reset now closed the socket and the picture came back in
   about 0.3 s; after 3 in 20 s it moved to software as designed. **Bug found:** the 30 s hardware
   retry starts at tier 0, which this tablet always refuses, and a refusal during a retry went
   straight back to software (next try 60 s). So on this tablet the chip would never come back.
2. Fix, commit 8525e7a: a configuration refusal at tier 0 during a retry moves on to tier 1 and keeps
   the retry going; a stall or a stuck run still ends it. 71 app tests pass. Installed with
   `make update` 13:55 to 13:58; all three on 8525e7a.
3. stuck again (13:59): 3 stuck resets, software at 13:59:24, retry after 30 s, tier 0 refused,
   tier 1, `hw_back` (30 frames shown). Back to 14.6 to 16.5 ms.
4. refuse (14:00): tier 0 and tier 1 refused, software; retry at 30 s failed (switch still on),
   next try 60 s as designed; switch cleared; retry at 14:02:09, `hw_back` 14:02:10.
5. stall (14:02): two output stalls (137 frames in about 1.5 s with none shown), software at
   14:02:54; switch cleared; retry at 14:03:24, `hw_back` at 14:03:25.
6. Note on screen (14:04, stall again): uiautomator found "Slower picture: the video chip stopped,
   trying it again" while on software; gone after `hw_back` (0 matches at 14:05:30).

Laptop side, 13:58 to 14:06: 21 reconnects, each logged "Keyframe requested from the helper"; the
first keyframe reached the tablet 11 to 34 ms after it attached (median 18 ms, 0 to 2 frames
skipped). Before the fix a reconnect waited for the periodic keyframe. 70 `tablet decoder:` lines
reached the journal from the app.

Settled, 14:05 to 14:06, nothing faked: encode to display p50 22.9 to 24.0 ms, p95 about 28 ms,
3 frames in flight; tablet decode and render p50 about 17 ms; about 90 frames a second. Before
(12:54, on software): p50 239 to 374 ms.

### Bugs seen along the way (not fixed here)

- Fix 3 (keep one decoder across reconnects) would cut the decoders built per hour, about 28 now.
- Building the app needs JDK 21 named explicitly; the Makefile doesn't do that.

### Undo

- Code: `git switch feat/handover-switch-notice` (this branch adds one commit on top), or
  `git revert <commit>` on `fix/decoder-recovery`.
- Test switch: `adb shell setprop debug.uscreen.fake_hw ""` (also cleared by a tablet restart).
- Tablet log: delete `Android/data/<app id>/files/diag/`; uninstalling the app removes it too.
- Installed build: `systemctl --user stop uscreen.service`, copy `uscreen`, `evdi_helper`,
  `uscreen-menu` and `uscreen-pro-gui` from `before-install-1346-r114/` to `~/.local/bin/`, copy
  `app-debug.apk.host` to `~/.local/share/uscreen/app-debug.apk`, check `sha256sum -c SHA256SUMS`
  in the backup folder, then `systemctl --user start uscreen.service`. On the next connect the
  daemon sees the version mismatch and puts d2b5ac9 back on the tablet itself.


## Not verified

- Why tier 0 is refused with error 1100 every time on this tablet, even on a fresh boot. Tier 1 is
  the chip without the low-latency hint and is fine at about 16 ms, so this costs little.
- Whether the real stuck resets come back in daily use; the new log and the minute summaries will
  show it (`Android/data/com.uscreen/files/diag/decoder.log` and `journalctl --user -u uscreen`).
- The missing arrow over Chrome (separate from this record): the helper got 9 "cursor off" events
  from GNOME between 12:40 and 12:52, a few with the pointer still on the tablet. Not matched to
  Chrome yet.

## Sources

- [`experiments_and_findings/114_decoder_fell_back_to_cpu.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/114_decoder_fell_back_to_cpu.md)
