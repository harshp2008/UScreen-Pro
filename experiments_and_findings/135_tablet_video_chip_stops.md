# 135: Why the tablet's video chip keeps stopping, and the "Slower picture" note that stays

**Date**: 2026-12-26, started 14:13 IST (end time at the bottom)
**Branch**: `fix/uscreen-decoder-failures` (from `origin/main` at 92d447f)
**Status**: in progress

Unattended work-queue run `uscreen-decoder-failures`, attempt 1, on the main laptop with the
tablet attached. Harsh, 26 Dec 13:34 IST: the tablet said "Slower picture: the video chip stopped,
trying it again", and he wants the reason found and fixed. 13:35: the note must show only while the
chip is really stopped, and go away by itself once it works again.

## Machine, tablet and tools

| | |
| :-- | :-- |
| Laptop | main laptop, hostname `harsh`, HP Laptop 15-fd1xxx |
| CPU | Intel Core Ultra 7 155H, 16 cores, 22 threads |
| RAM | 22 GiB |
| OS | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tablet | Samsung Galaxy Tab S9 FE+ (SM-X616B, serial on this laptop R52X708AEHK), Exynos 1380 (`s5e8835`), 7.3 GiB RAM, Android 16, build BP4A.251205.006.X616BXXSGEZI3, panel 2560x1600 at 90 Hz |
| Live UScreen at the start | daemon and tablet app 1.3.0-alpha.1+8f63253 (tablet app installed 25 Dec 15:17:51) |
| Live laptop encoder | `h264_vaapi` in the evdi helper (since 25 Dec 21:01; before that `libx264`, backup `config.toml.bak-20261225-encoder`), 1472x920 at 90 fps, QP 24, one keyframe a second |
| Tools | rustc 1.98.1, cargo 1.98.1, ffmpeg 6.1.1-3ubuntu5, adb 1.0.41, JDK 21 for Android builds, Android build-tools 36.0.0 |

Evidence kept local, never committed (it is Harsh's device log):
`~/uscreen-decoder-logs/20261226-1336/` (logcat and `dumpsys media.resource_manager` saved by the
coordinator at 13:36) and `~/uscreen-decoder-logs/r135/` (the app's own `decoder.log` files pulled
from the tablet at 14:15, 24 Dec 23:17 to 26 Dec 14:15, and the tables made from them).

## Done / To do / Bugs (running)

Done:
- Read record 114 (the first fix of this fallback, 18 Dec) and the code it added.
- Read the saved logcat and the tablet's decoder log for 39 hours (part 1 below).

To do:
- Reproduce the slowdown with a test, fix it, measure before and after on the tablet.
- Fix the note so it follows the real decoder state.
- README version, docs, draft PR, report.

Bugs found: see part 1 (B1 to B4).

## Part 1: what the logs say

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
  at about 5.2 million, a timestamp of about 52,000 s. Prime suspect; to be tested (part 2).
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
