---
title: "135 Why the tablet's video chip keeps stopping, and the \"Slower picture\" note that stays"
sidebar:
  order: 91
  label: "135 Why the tablet's video chip keeps stopping, and the \"Slo"
---

**Date**: 2026-12-26, started 14:13 IST (end time at the bottom)
**Branch**: `fix/uscreen-decoder-failures` (from `origin/main` at 92d447f)
**Status**: fix built and unit-tested; the after-run on the tablet is still to do (the tablet left USB at 14:58 and shut down around 16:45 to 16:49 with a flat battery); the live install was left as it was
**Verdict**: Three of the four bugs are found and fixed in the app (tier 0 refused, retries judged on one short wait and backed off to 10 minutes, the note tied to the tier), and the app now lives with the fourth (the chip slowing over a long laptop session), whose cause is not found yet.

| Field | Value |
| :-- | :-- |
| **ID** | 135 |
| **Date** | 2026-12-26 (as written in the file) |
| **Build** | `885e051`, `071ed26`, `432f977`, `343ceb6` (as written in the file) |
| **Verdict** | Three of the four bugs are found and fixed in the app (tier 0 refused, retries judged on one short wait and backed off to 10 minutes, the note tied to the tier), and the ... |
| **Raw results** | Kept in the repository under `experiments_and_findings/135_tools/`; not published. |

## What was tested

Unattended work-queue run `uscreen-decoder-failures`, attempt 1, on the main laptop with the
tablet attached. Harsh, 26 Dec 13:34 IST: the tablet said "Slower picture: the video chip stopped,
trying it again", and he wants the reason found and fixed. 13:35: the note must show only while the
chip is really stopped, and go away by itself once it works again.

### Machine, tablet and tools

| | |
| :-- | :-- |
| Laptop | main laptop, hostname `user`, HP Laptop 15-fd1xxx |
| CPU | Intel Core Ultra 7 155H, 16 cores, 22 threads |
| RAM | 22 GiB |
| OS | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tablet | Samsung Galaxy Tab S9 FE+ (SM-X616B, serial on this laptop DEVICE_SERIAL), Exynos 1380 (`s5e8835`), 7.3 GiB RAM, Android 16, build BP4A.251205.006.DEVICE_SERIAL, panel 2560x1600 at 90 Hz |
| Live UScreen at the start | daemon and tablet app 1.3.0-alpha.1+8f63253 (tablet app installed 25 Dec 15:17:51) |
| Live laptop encoder | `h264_vaapi` in the evdi helper (since 25 Dec 21:01; before that `libx264`, backup `config.toml.bak-20261225-encoder`), 1472x920 at 90 fps, QP 24, one keyframe a second |
| Tools | rustc 1.98.1, cargo 1.98.1, ffmpeg 6.1.1-3ubuntu5, adb 1.0.41, JDK 21 for Android builds, Android build-tools 36.0.0 |

Evidence kept local, never committed (it is Harsh's device log):
`~/uscreen-decoder-logs/20261226-1336/` (logcat and `dumpsys media.resource_manager` saved by the
coordinator at 13:36) and `~/uscreen-decoder-logs/r135/` (the app's own `decoder.log` files pulled
from the tablet at 14:15, 24 Dec 23:17 to 26 Dec 14:15, and the tables made from them).

### Done / To do / Bugs (running)

Done:
- Read record 114 (the first fix of this fallback, 18 Dec) and the code it added.
- Read the saved logcat and the tablet's decoder log for 39 hours (part 1).
- Tests that reproduce B2 and rule out four suspects for B1 (part 2).
- The fix for B2, B3 and B4 and the change that lives with B1, with unit tests (part 3).
- The before-run on his build (part 4).
- Docs, README version line, changelog, website page, draft PR #20.

To do (next run, once the tablet is back and charged):
- Install this branch's daemon and app with the backup below, and run the after-runs of part 4:
  `stuck 20 90`, `slow300 30 30`, `pts50000 120 0`.
- Find what inside a laptop session slows the chip (B1): the probe next to an aged session, and
  the `pts50000` run.

Bugs: B1 open (lived with, cause not found); B2, B3 and B4 fixed in the code, not yet seen fixed on
the tablet.

### Part 1: what the logs say



### The ladder, and which tiers are the chip

| Tier | Decoder | Hardware? |
| :-- | :-- | :-- |
| 0 | `c2.exynos.h264.decoder` with low-latency hints (realtime priority, operating rate, vendor keys) | yes, the video chip |
| 1 | `c2.exynos.h264.decoder` without the hints | yes, the video chip |
| 2 | `c2.android.avc.decoder` (Android's software decoder) | no: the CPU, the "slower picture" |

So only tier 2 is the slower path.

### Timeline from the tablet's own log (24 Dec 23:17 to 26 Dec 14:15)

Per 10 minutes, from the 5 s statistics lines (decode = frame fully arrived to the decoder handing
it back; "max" = worst frame in the 10 minutes):

| Time | Tier | Decode avg | p95 | Max | What happened |
| :-- | :-- | --: | --: | --: | :-- |
| 24 Dec 23:40 | 0 | 12.0 | 17.8 | 107 | 60 fps; tier 0 accepted |
| 25 Dec 00:30 | 1 | 13.7 | 17.0 | 52 | 90 fps from 00:28; tier 0 refused at every start since (B2) |
| 25 Dec 10:30 | 1 | 14.8 | 26.5 | 203 | max creeping up over the morning |
| 25 Dec 15:50 | 1 | 17.9 | 46.8 | 138 | tablet restarted at 15:09, app updated 15:17 |
| 25 Dec 17:50 | 1 | 28.2 | 175 | 244 | first "stuck" resets 18:05 |
| 25 Dec 19:10 | 2 | 39.2 | 60.8 | 200 | on software |
| 25 Dec 21:00 | 1 | 13.3 | 17.0 | 51 | daemon restarted (encoder switch to h264_vaapi): back to normal |
| 26 Dec 01:00 | 1 | 17.4 | 25.9 | 166 | creeping again |
| 26 Dec 02:30 | 1 | 18.9 | 28.4 | 216 | |
| 26 Dec 05:00 | 1 | 19.6 | 28.4 | 258 | stuck resets every few seconds |
| 26 Dec 06:20 | 2 | 37.3 | 58.3 | 239 | on software; every retry since failed |
| 26 Dec 13:40 | 1 | 13.4 | 17.0 | 101 | daemon restarted 13:42:22, retry 13:43:53 worked at once |

Stuck resets per hour: 25 Dec 15:00 one (during the app update), 18:00 114, 19:00 15, 20:00 6;
26 Dec 06:00 12, then 6 an hour (each one a failed retry) to 13:00.

### What this rules in and out

- **The h264_vaapi switch is not the cause.** The same creep and the same fall to software happened
  on 25 Dec 15:17 to 19:10 with `libx264`, three hours before the switch at 21:01.
- **Decoders piling up is not the cause.** The app releases every decoder (ResourceManager: "remained
  hw codec count 0" after each one; at 13:36 it held only the software decoder). And the retry at
  13:43:53 worked in the same app process, on the same tablet boot, with 325 decoders built since
  boot, 90 s after the daemon restarted.
- **Rebuilding the decoder does not clear it.** At 18:10 on 25 Dec the stuck path rebuilt the
  decoder every 2 to 7 s and every new decoder was slow at once. Only a daemon restart (or a tablet
  restart) cleared it. So what grows lives in the laptop's stream session, not in the decoder object.
- One thing in the stream grows with the daemon session: the frame sequence number. It starts at 0
  when the capture pipeline starts (`H264AnnexBPacketizer::new`), and the app sends it through the
  decoder as the presentation timestamp, 10 ms a step (`ptsFor`). After 16 hours at 90 fps it stands
  at about 5.2 million, a timestamp of about 52,000 s. Tested in part 2: not the cause in the
  decoder itself.
- The stuck resets fall at the same point of the second (…:xx.895 to .899) for minutes on end, so
  something once a second sets them off; the laptop sends a keyframe once a second.

### Bugs found so far

- **B1** The hardware decoder gets slower over a long stream session until frames sit in it for over
  200 ms; the app then calls it stuck and falls to software. Cause under test (part 2).
- **B2** Tier 0 is refused at every start at 90 fps: the Exynos driver logs `MFC_Get_RealTimePriority:
  failed to get real time resource`, MediaCodec error 1100 (0x44c, `ERROR_INSUFFICIENT_RESOURCE`).
  The app configures the decoder at the screen size (2560x1600) with a realtime priority and an
  operating rate of 90, more than the chip grants as realtime; at 60 fps the same request was
  accepted (24 Dec). The stream is only 1472x920.
- **B3** A hardware retry is judged on a single stuck reset in its first 0.3 s. Every retry from
  06:20 to 13:33 (19 in the saved logcat alone) ended that way, then waited 10 minutes (the 600 s
  cap), so the picture stayed on software for 7 hours.
- **B4** The note: to check in part 4 how it follows the tier.

### Part 2: tests that reproduce it, and what they rule out (26 Dec 14:20 to 14:50 IST)



### The decoder probe

`135_tools/DecoderProbe.java` is a small Java program run with `app_process` on the tablet, so it
needs no install and shows nothing: it feeds a saved H.264 stream to one decoder at a fixed frame
rate, with the app's settings (size, hints, priority, operating rate, timestamps), into an
`ImageReader`, and prints decode time and input-buffer waits every 5 s. Build and run:
`135_tools/README.md`. The streams were made on the laptop with ffmpeg 6.1.1 (`h264_vaapi` with
the evdi helper's settings: QP 24, no B-frames, one keyframe a second, 1472x920 at 90 fps; and the
same picture with `libx264`), in a throwaway sandbox under /tmp. Every run below shared the
tablet with the live UScreen app (tier 1, picture on screen).

### B2 reproduced: why tier 0 is refused

| Run | Configured | Hints | Result |
| :-- | :-- | :-- | :-- |
| T0-screen | 2560x1600 at 90 | realtime priority 0, rate 90 | **refused, error 1100** |
| T0-screen-noprio | 2560x1600 at 90 | rate 90, no priority key | **refused, error 1100** |
| T0-screen-prio1 | 2560x1600 at 90 | priority 1 (not realtime) | accepted, avg 11.3 ms, max 43 |
| T0-screen60 | 2560x1600 at 60 | realtime, rate 60 | accepted, avg 11.4 ms, max 50 |
| T0-stream | 1472x920 at 90 | realtime, rate 90 | accepted, avg 11.6 ms, max 73 |

So the chip turns down realtime decoding of a 2560x1600 picture at 90 frames a second, and the app
asked for exactly that because it configured the decoder at the screen size, not the stream size.
At the stream's real size the same request is accepted.

### B1: what does not slow the chip

| Run | What it tests | Decode avg / p95 / max (ms), 15 to 20 s | Waits over 200 ms |
| :-- | :-- | :-- | --: |
| A0 | timestamps from 0 | 11.4 / 16.9 / 120 | 0 |
| A5000 | timestamps from 5,000 s | 10.9 / 14.9 / 28 | 0 |
| A52000 | timestamps from 52,000 s (16 h of a session) | 11.0 / 14.9 / 63 | 0 |
| first900 | the first 900 frames of a 200,000-frame `h264_vaapi` encode (37 min) | 10.6 / 15.0 / 41 | 0 |
| last900 | the last 900 frames of the same encode | 10.9 / 15.2 / 50 | 0 |

- The size of the timestamp makes no difference inside the decoder.
- An encoder that has run a long time does not produce a stream that is harder to decode: the
  first and last minutes of a 37-minute encode decode the same. Limit of this test: that encode
  loops one still picture (encoding 37 minutes of moving test picture took too long for this run),
  and 37 minutes is short of the 6 to 10 hours it took on the tablet. And the stream starts a new IDR
  picture every 180 frames, so nothing in the bitstream grows.
- Not tested yet: the timestamp in the app's whole picture path (decoder, SurfaceTexture, the
  sharpen pass, SurfaceView with `eglPresentationTimeANDROID`), which the probe leaves out. The test
  switch `pts<seconds>` (part 3) makes the app's own timestamps start that far on, so one run
  answers it without waiting hours.

### B1: where the time goes (laptop journal, 30-minute buckets)

The laptop measures each frame from sending to on-screen ("e2e") and the tablet reports its own
part (frame fully arrived to on screen, "tablet"). The rest, e2e minus tablet, is time before the
frame has arrived: the wire and the app's receive thread.

| Session | Time | e2e p95 | tablet p95 | e2e − tablet p95 |
| :-- | :-- | --: | --: | --: |
| libx264 | 25 Dec 15:30 | 55 | 38 | 18 |
| libx264 | 25 Dec 17:00 | 157 | 138 | 19 |
| libx264 | 25 Dec 18:00 | 210 | 188 | 22 |
| h264_vaapi | 25 Dec 21:00 | 28 | 22 | 6 |
| h264_vaapi | 26 Dec 00:00 | 67 | 25 | 42 |
| h264_vaapi | 26 Dec 03:00 | 122 | 28 | 94 |
| h264_vaapi | 26 Dec 06:00 | 173 | 31 | 142 |
| software | 26 Dec 09:00 | 58 | 54 | 4 |

Both sessions grow. With `libx264` the decode itself slowed; with `h264_vaapi` decoded frames
stayed quick but the receive thread waited longer and longer for the chip to take the next frame
(the app feeds the decoder from its receive thread, so a wait there shows up as time before
arrival). On software the extra time disappears. So it is the chip that gets slow, in two
different ways for the two encoders, over one laptop session.

The laptop's side of the same `h264_vaapi` session stayed level all night (journal, 30-minute
means): 600 to 970 kbps, about 1 kB a frame (a mostly still desktop), 79 to 88 frames a second,
encode 5 to 9 ms, no frame aged out except two short bursts at 05:00 and 06:00 while the tablet was
already stuck. Only the frames in flight grew (worst 6 at 21:00, about 20 by 03:00), which is the
tablet's growing wait, not a cause. So the stream does not change over the session.

The tablet ran at a load average of 18 to 20 the whole time (8 cores), with 5,700 threads, 250 to
390 MB of free RAM and 2 GB in swap; the UScreen app itself used about 1.1 cores on a still picture.


## Result

### Part 3: the fix (commits 885e051, 071ed26, 432f977, 343ceb6, f2223b9)

The ladder's rules moved out of `VideoReceiver` into `video/DecoderLadder.kt`, a plain class with a
clock passed in, so every rule has a unit test (`DecoderLadderTest`, 17 tests).

| Bug | Change | Undo |
| :-- | :-- | :-- |
| B2 | The decoder is configured at the stream's size (1472x920) once the laptop has said it, not the screen's. If tier 0 was refused at a larger size, the ladder tries tier 0 once more at the stream size. | revert 885e051 (the `cfgW`/`cfgH` lines in `setupCodec` and `onStreamSize`) |
| B1 (living with it) | "Stuck" now means no free input buffer for 1 s (was 200 ms) on a decoder that has shown 30 frames, 2 s on a fresh one. Three stuck resets within 20 s make a stall. A fresh decoder that freezes before its first frame counts as a stall at once (f2223b9), so a chip that has really stopped still falls back in about 5 s (unit test) and does not freeze for 12 to 14 s. A chip that is only slow late in a session stays in use. | `STUCK_MS`/`STUCK_FRESH_MS` in `DecoderLadder.kt` back to 200; revert f2223b9 for the fresh-decoder rule |
| B3 | The back-off between hardware retries is capped at 2 minutes (was 10). A retry is judged by the same stuck rule as above, not by one 200 ms wait in its first 0.3 s. | `RETRY_MAX_MS` back to 600_000 |
| B4 | The note follows the picture: it shows with the first frame the software decoder puts on screen, and goes away once the chip has shown 30 frames in a row (about a third of a second), whatever the tier. Before, it was tied to tier 2 and cleared only on a retry's success. | revert 885e051 |
| B4 (look) | The note uses the theme's shape and type (`shapes.small`, `labelLarge`), fades in and out on the expressive motion scheme, keeps light text in the light theme too (its scrim is black), and TalkBack reads it politely when it appears. | revert 071ed26 |

Test switches added (only adb can set a `debug.*` property): `slow<ms>` (once a second the chip
frees no input buffer for that many ms) and `pts<seconds>` (timestamps start that many seconds on).

Material 3 Expressive (rule 14), compose-bom 2025.09.00, material3 1.5.0-alpha04: the note keeps
its black 70 % scrim and its own bottom-centre place instead of a `Snackbar`. Deviation, with
reason: it sits on the video, where record 133 already counts black/white alpha overlays as
deliberate (they must read over any picture), it takes no touches and has no action, and the
theme's `inverseSurface` would come out purple (record 133, C1). Everything else follows the theme
roles.

Unit tests, 26 Dec 16:13 on the head of the branch: `./gradlew testDebugUnitTest --rerun-tasks`
90 tests, 0 failures, 0 errors, 0 skipped (`DecoderLadderTest` 17), 63 s. The host (Rust) code is
not changed by this branch, so its tests were not run.

### Part 4: before and after on the tablet

Set-up: the work queue's QUIET flag set at 14:55 (until 17:55). Laptop load at 14:55: load average
2.15 / 3.49 / 2.69, 12 `claude` processes, busiest processes gortex 18 %, evdi_helper 17 %,
gnome-shell 12 %. Tablet: load average 18.5 to 20 all afternoon (see part 2).

Each run is `135_tools/switch_run.sh`: switch on, app restarted the way the daemon starts it,
the note sampled about every 3 s with uiautomator, switch cleared, sampling on, then the run's
decoder events from the laptop journal.

### Before: his build, 1.3.0-alpha.1+8f63253 (26 Dec 14:56 to 14:58 IST)

Run `before-stuck`: switch `stuck`. Meant to be on for 20 s; it was on for 72 s (14:56:42 to
14:57:54), because the script counted samples and each takes about 3.4 s (fixed since: by elapsed
time).

| Time | Event |
| :-- | :-- |
| 14:56:44 | decoder created at 2560x1600, tier 0 refused (error 1100, B2), tier 1 |
| 14:56:44 to :47 | six stuck resets of 200 ms, two stalls |
| 14:56:47 | software (tier 2): **3 s from the first stuck to software** |
| 14:57:17 | retry after 30 s; tier 0 refused again, tier 1 stuck at once (switch still on); next try in 60 s |
| 14:57:54 | switch cleared |
| 14:58:18 | retry after 60 s; tier 0 refused, tier 1 |
| 14:58:19 | `hw_back`: **25 s from clearing the switch to the chip**, set by where the 60 s back-off happened to stand; it can be up to 10 minutes |
| 14:58:26 | the tablet left USB (kernel: `usb 3-2: USB disconnect`), 7 s after `hw_back` |

The note was on in every sample from the first (14:56:43) to the last one before the tablet left
(14:58:14). Whether it went away after `hw_back` could not be seen: the next sample came after the
tablet had gone. The tablet's removal was not part of the test (the run only restarts the app); it
was unplugged.

### After: this branch, 1.3.0-alpha.1+8fcd653 (not run)

Not run. The tablet left USB at 14:58:26 and did not come back (watched every 10 s from 15:12).
Duet, 16:50: the tablet shut down around 16:45 to 16:49 because its battery ran out, and the
after-tests are not to be run in this run. They are to be done once the tablet is back and charged.

**Invalid from 16:40 on:** anything from 16:40 on in this run's files is not a measurement. The
tablet was off USB from 14:58 and its battery was running flat, so the read-only monitor's samples
(`~/uscreen-decoder-logs/r135/monitor/monitor.txt`, kept local) after 14:57:06 hold only "device not
found", and nothing in this record comes from them. A flat battery can also slow the chip (power
saving), so no reading taken while the battery was going down should be compared with the after-run. The daemon and the app of this branch are built and ready
(`target/release/uscreen` reports `uscreen 8fcd653`; the APK is 1.3.0-alpha.1+8fcd653, version
code 23, signed with the same debug key as the installed app, so `adb install -r` takes it).
They were **not** installed: an install that cannot be checked on the tablet would only leave him
an unverified build. The live install is unchanged (daemon and app 1.3.0-alpha.1+8f63253).

What the after-runs should show, from the unit tests and the probe:

| Run | Before (measured) | After (expected) |
| :-- | :-- | :-- |
| tier 0 at start | refused, error 1100, every start | accepted at 1472x920 (probe T0-stream) |
| `stuck 20 90`: first stuck to software | 3 s | about 5 s (slower on purpose: the price of not falling back on a chip that is only slow) |
| `stuck 20 90`: switch cleared to chip back | 25 s here, up to 10 min | at most 2 min |
| note after the chip is back | stayed until a retry worked | gone after 30 chip frames |
| `slow300 30 30` | (not run) software after 3 s | stays on the chip |
| `pts50000 120 0` | (not run) | B1 test: if it slows, the timestamp in the picture path is the cause |

### Choices made (each with how to undo it)

| Choice | Why | Undo |
| :-- | :-- | :-- |
| Live with B1 (longer stuck limits) before its cause is found | It takes hours to grow, so its cause could not be found in one run; the fallback was the real harm | `STUCK_MS`/`STUCK_FRESH_MS` back to 200 |
| Back-off cap 2 minutes, not 10 | A retry on a working chip costs one decoder build; 10 minutes of software costs the picture | `RETRY_MAX_MS` back to 600_000 |
| The note follows frames on screen, not the tier | Harsh asked that it reflect the actual state | revert 885e051 |
| Note keeps the black scrim, not an M3 `Snackbar` | Over video; record 133; `inverseSurface` is purple (C1) | revert 071ed26 |
| Backup in `~/.local/share/uscreen-backups/` (the project's own place for them, see `docs/fix-history.md`), not a /tmp sandbox | A backup must outlive a reboot | delete the folder; it holds only copies |
| Not install the branch without the tablet | An unverified build should not replace his working one | none needed |
| Test switches through `debug.uscreen.fake_hw` | Only adb can set `debug.*`, so no user can hit them | revert 432f977 and 343ceb6 |

### How to go back

The live install was not changed. If the after-run is done and something misbehaves:

1. In `~/.local/share/uscreen-backups/before-install-r135-1505/` run `sha256sum -c SHA256SUMS`,
   then `cp --remove-destination uscreen ~/.local/bin/uscreen` and
   `cp --remove-destination host-app-debug.apk ~/.local/share/uscreen/app-debug.apk`.
2. `systemctl --user restart uscreen.service`. At the next plug-in the daemon sees the app's
   version differ from its own and reinstalls its bundled APK (with a downgrade retry), or run
   `adb install -r -d .../tablet-base.apk` at once.
3. Revert the branch: close PR #20; nothing is merged.

### NEEDS_HARSH

- Charge and plug in the tablet, and allow the after-run (it restarts the UScreen app several times over about
  10 minutes and installs this branch's build, with the backup above as the way back).
- B1's cause: the tests left need a session that has run for 6 hours or more; keep one going and
  say when it is slow, or let a run keep the daemon running overnight.

**Ended**: 26 Dec 2026 16:55 IST (stopped by Duet at 16:50: tablet battery flat).


## Not verified

Known: it builds up over one laptop session of hours; it survives decoder rebuilds and stream
reconnects; a daemon restart or a tablet restart clears it; it is not the encoder switch, not
decoders piling up, not the bitstream and not the timestamp inside the decoder. Not known yet: what
inside the session grows. It cannot be watched growing in under an hour or two, so this run made the
app **survive it** (part 3) and left the tests to find it: the probe run next to an aged session (if
the probe is slow too, it is the chip or the tablet; if not, it is the app's stream), and the `pts`
test switch.

## Sources

- [`experiments_and_findings/135_tablet_video_chip_stops.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/135_tablet_video_chip_stops.md)
