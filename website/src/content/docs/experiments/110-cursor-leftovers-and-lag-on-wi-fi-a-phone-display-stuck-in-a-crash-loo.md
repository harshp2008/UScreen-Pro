---
title: "110 Cursor leftovers and lag on Wi-Fi, a phone display stuck in a crash loop, and a USB..."
sidebar:
  order: 71
  label: "110 Cursor leftovers and lag on Wi-Fi, a phone display stuck"
---

Date: 17 December 2026, 22:37 to 22:55 IST. Machine: Main laptop (HP Laptop 15, GNOME 46 Wayland,
Intel iHD VA-API driver, Realtek rtw89 Wi-Fi). Installed build `70c4672` (record 109). Tablet SM-X616B
(Galaxy Tab S9 FE+), phone SM-A556E (Galaxy A55). Branch `feat/seamless-handover`, not pushed.

| Field | Value |
| :-- | :-- |
| **ID** | 110 |
| **Date** | not recorded |
| **Build** | `70c4672` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner reported (17 Dec, 22:36 IST)

1. On Wi-Fi, moving the mouse quickly between screens leaves false cursor images on the tablet. They
   clear when the mouse comes back onto the tablet. They should not appear while the mouse is on the
   laptop.
2. Wi-Fi needs less lag and fewer bugs before he can recommend the app.
3. The docs should warn that a laptop USB port often cannot power the tablet. On his Tab S9 FE+ the
   screen kept turning off over USB.


## Result

### Finding 1: the phone's virtual display was crash-looping (MEASURED)

After the record 109 install the phone joined as a second UScreen display by itself (it had a saved
Wi-Fi address, and the new secure discovery found it). From 22:27 IST its display was stuck in a loop:

| What (daemon journal, 21:50 to 22:38 IST) | Count |
| :-- | --: |
| Encoder restarts ("the encoder stream lost sync") | 8 |
| `h264_vaapi` "internal encoding error" lines | 34 |
| Phone display mode set to 2340x1080 | 17 |
| Tablet output moved by the layout change, between (1920,0) and (1920,81) | 37 |
| Compositor main-loop probe, worst round trip per minute while looping | 289 to 456 ms |
| Same probe in a minute without a phone restart (22:43:13) | 36 ms |

So every 40 s or so GNOME added and removed a monitor, moved the tablet's screen, and froze its main
loop for up to about 0.45 s. That alone can feel like lag, a jumping mouse and stale pixels. Both of
the owner's Wi-Fi tests (22:27 and 22:34 IST) happened while it was looping.

### Cause: the copy-free encoder fails at some sizes

The copy-free path (record 107, round 4) hands the helper's own NV12 buffers to the encoder as
user-pointer VA surfaces. The driver accepts such a surface at any size, but encoding from it fails
unless the size is right. Measured with `zcbench` (`userptr` mode, 10 to 30 frames each) on this laptop:

| Size | Width % 64 | Height % 16 | Copy-free encode |
| :-- | --: | --: | :-- |
| 2560x1600 (tablet) | 0 | 0 | works |
| 2304x1600, 2304x1088, 2304x1152 | 0 | 0 | works |
| 2560x1088, 1920x1088, 1920x1200, 2048x1536, 2368x1088 | 0 | 0 | works |
| 2340x1080 (phone), 2340x1088, 2340x1600 | 36 | 8 or 0 | fails |
| 1920x1080, 2560x1080, 2048x1080, 2304x1080 | 0 | 8 | fails |
| 2352x1080, 2368x1080, 2400x1080, 2432x1080 | not 0 | 8 | fails |

Rule found: width a multiple of 64 and height a multiple of 16. The copy path (`upload` mode) works at
every size tried, at 44 to 68 fps for 2340x1080-class sizes. This also means any 1080-high screen (a
very common phone and tablet height) would have crash-looped for anyone using this build.

### Fix (commit on `feat/seamless-handover`, built, NOT installed)

`host/evdi/helper_encode.h`:

- The copy-free path is used only when the width is a multiple of 64 and the height a multiple of 16.
  Other sizes take the one-copy path, and the log says why.
- If an encode from a user-pointer surface still fails (another driver), the helper reopens the
  encoder on the copy path and drops only that one frame, instead of ending the stream.

Built and compiled cleanly with `-Wall` to `/tmp/zcfix/evdi_helper`. Not installed: installs are on
hold while the alpha roadmap task works, and testing it live means restarting the phone's display.

### What was tried on the machine to stop the loop

- `uscreen pause-device 192.0.2.10:34613` and `uscreen pause-device DEVICE_SERIAL`: both answered
  `OK PAUSED`, but the helper kept restarting. To undo: `uscreen resume-device DEVICE_SERIAL`.
- Cleared the phone's `wifi_address` in `~/.config/uscreen/config.toml` (backup in
  `~/.local/share/uscreen-backups/before-phone-unlink-2243/config.toml`) and ran `adb disconnect`.
  Within 16 s the daemon found the phone again over mDNS and wrote the address back.
- Not done yet, waiting for the owner's yes: turn off Wireless debugging on the phone.

### Bugs found along the way (not fixed yet)

- Rediscovery (record 109) brings back a phone whose saved address the user cleared. A device the
  user removed should stay removed.
- Config writes on a device change touch other values: the journal shows "fps = 60 (was 90)" and
  "width = 2560 (was 2340)" lines when the phone connects. Needs its own look.
- The install put the new app on the phone too ("APK check DEVICE_SERIAL ... queueing adb install -r").

### Finding 2: why a cursor image stays on the tablet (REASONED, not yet tested)

The installed build draws the cursor into the video (`cursor events off: cursor composited into the
stream`). When the pointer leaves the tablet, the helper's boundary thread (polls the pointer every
16 ms) resizes a 1-pixel window once so GNOME draws one more frame without the arrow. If that one
frame was drawn before GNOME took the cursor off the tablet's output, nothing repaints afterwards on a
still screen, so the arrow stays until the pointer comes back. Fast moves make that race more likely.
The layout changes from finding 1 make it worse: the helper re-reads the tablet's position only once
a second, so for up to a second after each change it tests the pointer against the old position.

Fix (built, not installed): `host/evdi/helper_boundary.h` sends two more nudges, 60 ms and 200 ms
after the pointer leaves, and cancels them if it comes back. Cost: two extra frames per exit.

GUESS, not checked: under Wayland the helper reads the pointer through XWayland, which may not see
moves over native Wayland windows. If leftovers remain after these fixes, that is the next thing to
check, and the tablet-drawn cursor (record 107) avoids the problem entirely.

### Finding 3: Wi-Fi latency (MEASURED)

From the daemon's 5 s latency lines (median of the windows):

| Window (IST) | Link | Encode to tablet screen p50 / p95 | Network part ("wire") | Laptop capture to screen p50 / p95 |
| :-- | :-- | :-: | :-: | :-: |
| 22:10 to 22:27 (203 lines) | USB | 21.9 / 27.2 ms | 4.8 ms | 30.0 / 37.4 ms |
| 22:34:50 to 22:36:47 (24 lines) | Wi-Fi | 25.1 / 36.7 ms | 7.7 ms | 28.9 / 39.1 ms |
| 22:37 to 22:38:50 (18 lines) | USB | 23.0 / 29.7 ms | 5.5 ms | 43.6 / 47.6 ms (4 lines) |

The tablet's own decode and draw is about 17 ms on both links, the largest single part.

The Wi-Fi link itself is very good:

- Tablet: 5 GHz, 866 Mbit/s, RSSI -28 dBm. UScreen holds a low-latency Wi-Fi lock (`WifiLockManager`:
  `UScreen::StreamingWifiLock type=4`).
- Laptop: channel 149, 80 MHz, VHT-MCS 8, signal -29 dBm. Power save is off (`iw`: "Power save: off";
  NetworkManager `wifi.powersave = 2`).
- Ping from the tablet to the laptop, 60 pings: min 1.32, p50 1.9, p90 3.22, max 7.16 ms.

So Wi-Fi adds about 3 ms in the middle and about 10 ms at the slow end. Most of that is not the radio
(about 1 ms each way) but the adb tunnel: video goes through adbd, adb's own TLS and the adb server,
because the daemon only listens on 127.0.0.1.

Options, not built (each waits for the owner's go):

1. A direct, encrypted connection over the home network for the video (key exchanged once over adb),
   skipping the adb tunnel. Expected: a few ms less and a steadier slow end. A design change.
2. Faster tablet decode and draw (17 ms): worth its own research.
3. The fixes above remove the freezes, which are likely the biggest thing felt as Wi-Fi lag today.

### Documentation added

- Troubleshooting (website and `docs/`): "The tablet screen keeps turning off while it is plugged
  into the laptop". It says a laptop port often cannot power the tablet, gives the measured 1.0 A
  drain on USB, and suggests a separate charger or power-delivery hub, Dim when idle, or Wi-Fi.

### Update, 23:10 to 23:23 IST: the phone kept starting a display by itself (MEASURED)

The owner was not using UScreen on the phone, but the laptop's taskbar kept appearing and
disappearing. The coordinator counted 7 display drops in 5 minutes at 23:10 IST. At this point the
phone was plugged in over USB as well as on Wi-Fi.

Why the phone started at all: the daemon starts a display for any device that has a saved profile
(`[tablets.<serial>]` in the config), with no prompt. The phone had one from an earlier test. Before
record 109 the phone was rarely reachable over adb, so it never came up. Record 109 made it
reachable over secure wireless debugging and found it again over mDNS, so the old profile was
enough to start it.

Why the earlier pause made it worse: a paused device is skipped by the code that tears sessions
down, so `uscreen pause-device` kept the crashing session alive instead of stopping it.

What was done (laptop side only, nothing on the phone changed):

1. Removed the phone's two profiles, `[tablets.DEVICE_SERIAL]` and `[tablets."192.0.2.10:34613"]`, from
   `~/.config/uscreen/config.toml`. Backup: `~/.local/share/uscreen-backups/before-phone-unpair-2318/config.toml`.
2. `uscreen resume-device 192.0.2.10:34613`, so the paused session could be torn down.

Result: "Device on Slot 2 disconnected (192.0.2.10:34613)" at 23:20:21. In the next 2 minutes there
were 0 new phone displays, 0 encoder restarts, and the daemon did not write the profile back. The
tablet kept streaming.

Still open: the compositor probe still logs a worst round trip of 271 to 347 ms once a minute (another
line in the same minute reads 8 to 167 ms). That is no longer the phone and needs its own look.

Undo: copy the backup above back to `~/.config/uscreen/config.toml`. The phone then starts again the
next time it is reachable, and loops again until the record 110 helper fix is installed.

Bugs added to the list:

- A device with a saved profile starts a display on its own, with no prompt. Proposed fix (waits for
  the owner): only start on its own a device the user picked as a display; anything else asks first
  on the laptop.
- `pause-device` blocks teardown, so a crashing paused session keeps looping.

### Undo

- Helper fixes: revert the commit on `feat/seamless-handover`, or remove the size check and the
  trailing nudges in `helper_encode.h` and `helper_boundary.h`. Nothing is installed.
- Config: copy the backup above back to `~/.config/uscreen/config.toml` (the daemon had already put
  the phone's address back).
- Paused devices: `uscreen resume-device DEVICE_SERIAL` and `uscreen resume-device 192.0.2.10:34613`.
- Docs: remove the troubleshooting entry.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/110_wifi_cursor_leftovers_and_lag.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/110_wifi_cursor_leftovers_and_lag.md)
