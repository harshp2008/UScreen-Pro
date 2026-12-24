---
title: "113 A faster USB/Wi-Fi handover, with a choice of what the tablet shows"
sidebar:
  order: 74
  label: "113 A faster USB/Wi-Fi handover, with a choice of what the t"
---

Date: 18 December 2026, 01:55 to 02:35 IST. Machine: Main laptop (HP Laptop 15, GNOME 46 Wayland).
Branch `feat/handover-switch-notice` (off `fix/tablet-cursor-default` at `4b5cc65`), commit `d2b5ac9`,
not pushed. Status: built, unit-tested, INSTALLED on the laptop, the tablet (SM-X616B) and the phone
(SM-A556E). The live cable test is still Harsh's to do; timings below are from before the change.

| Field | Value |
| :-- | :-- |
| **ID** | 113 |
| **Date** | not recorded |
| **Build** | `d2b5ac9` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner reported (18 Dec, 02:09 IST)

After record 112 was installed, the cursor was smooth with no copies. But when the cable went in or
out, the tablet showed the "Waiting for UScreen desktop" screen for a moment, and the laptop's arrow
moved over that screen's text. He asked whether the screen is needed at all, what delay is built in,
and for options (no code at that point).

### What was measured before the change (5646459)

- The waiting screen shows after 1500 ms with no picture (`ConnectionScreen.kt`, the
  `onboardingGraceOver` delay).
- After any drop, the app waited a flat `ReconnectPolicy.RETRY_INTERVAL_MS` = 2000 ms before it tried
  again, in the four `VideoReceiver` catch blocks and in `TouchCapture.scheduleReconnect`.
- Wi-Fi to USB, from the daemon's journal: socket closed 02:04:14.70, reconnect 02:04:16.71 (2.01 s);
  again 02:10:04.68 to 02:10:06.71 (2.03 s). Almost all of the gap was that fixed 2 s wait.
- USB to Wi-Fi: the input link was back 0.44 s after the switch; the picture 1.7 s after.
- The arrow is a SurfaceControl layer at the top of everything (`CursorLayer.kt`, z = Int.MAX_VALUE),
  fed by the input link, which reconnects on its own and sooner. So the arrow kept moving while the
  picture was gone. The laptop's virtual display stays up during a handover.

### What Harsh chose (18 Dec, 02:18 IST)

Build both styles as a setting; Notice as the default; the notice must be possible to turn off. His
worry: with no USB and no Wi-Fi at all, the waiting screen must still appear.

### The change (commit `d2b5ac9`, 10 files, about +170 lines)

1. **Quick retries** (`HostLink.kt`): `ReconnectPolicy.QUICK_RETRY_MS = 250, 250, 500, 500, 1000` ms,
   then the old 2000 ms for good (`retryDelayMs(n)`). Used by `VideoReceiver` and `TouchCapture`;
   the count goes back to 0 on the first picture or when the input link opens. The quick tries add up
   to 2.5 s, so a lost link is not hammered for long. A host that shut down on purpose still waits 2 s.
2. **New setting** (`Prefs.kt`, key `link_change_style`): Settings > Connection > "When the
   connection changes", with three chips:
   - **Notice** (default, 0): the last picture stays on screen during the gap, then a small pill
     at the bottom, "Switched to Wi-Fi" / "Switched to USB", shows for 1.5 s. It says
     "Reconnected over USB/Wi-Fi" when the link type did not change (for example after Apply).
   - **Screen** (1): a short dark "Switching connection…" screen during the gap, with the arrow hidden.
   - **Nothing** (2): no screen and no pill.
3. **Arrow hiding** (`CursorOverlayView.kt`, `CursorLayer.kt`): a new `setHidden()` on the cursor
   sink. The arrow is hidden while the switch screen or the waiting screen shows.
4. **No-link case, Harsh's question**: in every style, the "Waiting for UScreen desktop" screen still
   appears after 1.5 s with no picture, as before, and now the arrow is hidden over it. So with no
   USB and no Wi-Fi you still see that nothing is connected.

Choices made without asking, each easy to undo:

- The quick retries apply to every drop, including app start and a stream restart after Apply, not
  only to a cable change. Undo: set `QUICK_RETRY_MS` to an empty array.
- The pill picks "USB" or "Wi-Fi" from Android's USB state (cable with data connected). So if the
  tablet is on the laptop's cable but streaming over Wi-Fi, it wrongly says USB. A better source is
  the transport the daemon reports; left for later.
- In Notice and Nothing styles, the arrow stays visible over the frozen last picture for the short gap
  (about 0.5 s expected), because hiding it would look like a flicker.
- The pill and the switch screen are drawn only in the main display mode, not in pen-only or touchpad
  mode.

### Tests

- `./gradlew assembleDebug testDebugUnitTest`: 66 tests, 0 failed, 0 skipped. New `LinkChangeTest`:
  the retry ladder (250, 250, 500, 1000, then 2000 and still 2000 at try 500) and the four pill texts.

### Install (18 Dec, 02:24 to 02:33 IST)

- Backup first: `~/.local/share/uscreen-backups/before-install-0225-r113/` (laptop binaries, host APK,
  `config.toml`, the service files, and both devices' APKs, all 5646459, with `SHA256SUMS`).
- `make update` from the branch: daemon, helper, tray and desktop app on `d2b5ac9`; service restarted
  02:28:32.
- Tablet: the daemon updated it by itself on connect: "APK check DEVICE_SERIAL: device 5646459 != host
  d2b5ac9", install started 02:28:34.6, finished 02:29:00.2 (26 s), app back on the stream 02:29:02.
  `firstInstallTime` unchanged (1 Dec), so settings were kept.
- Phone: `adb install -r` over USB, 02:33:03 to 02:33:25 (22 s), `d2b5ac9`.
- Check at 02:33: tablet's top app is UScreen, the screenshot shows a live desktop (not the dark
  waiting screen), no crash lines in the tablet log.

### Not yet checked (needs the cable pulled by hand)

- The real Wi-Fi to USB and USB to Wi-Fi times with the quick retries (expected about 0.3 to 0.8 s
  instead of 2 s), read from the journal (`Client connected`, `[TRANSPORT-SWITCH]`).
- That the last picture stays on screen in Notice style during the gap.
- The switch screen and the hidden arrow in Screen style; the waiting screen with no link at all.


## Result

### Bugs seen along the way (not fixed here)

- At the 02:28:32 connect the daemon again logged `Config written: fps = 60 (was 90), ...
  wifi_address = "" (was "192.0.2.10:35049")`: the config clobber from records 110 and 112.
- The tablet still reports `transport: "auto"`.

### Undo

- Only the look: tablet app Settings > Connection > "When the connection changes" > Nothing.
- Code: `git revert d2b5ac9` on `feat/handover-switch-notice`, then `make update`.
- Back to exactly 5646459 without building: copy the files from
  `~/.local/share/uscreen-backups/before-install-0225-r113/` back to `~/.local/bin/` and
  `~/.local/share/uscreen/app-debug.apk`, `systemctl --user restart uscreen`; the daemon then puts the
  5646459 APK back on the tablet on its next connect. For the phone: `adb -s DEVICE_SERIAL install -r -d
  apk/DEVICE_SERIAL-base.apk` from that folder.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/113_handover_switch_notice.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/113_handover_switch_notice.md)
