---
title: "Troubleshooting and FAQ"
---

Run `uscreen doctor` first. It checks the kernel modules, `/dev/uinput` permissions, tools, orphaned processes, the tablet over adb, the negotiated display mode, the tablet's codec support, colour settings and the config file, and prints a fix for each problem it finds.

## "Failed to start helper" / "evdi-helper exited prematurely"

No EVDI device exists and creating one needs root. Check `cat /sys/devices/evdi/count`. If it prints 0:

```bash
# for this boot
echo 1 | sudo tee /sys/devices/evdi/add
# for every boot
echo 'options evdi initial_device_count=2' | sudo tee /etc/modprobe.d/uscreen-evdi.conf
sudo modprobe -r evdi && sudo modprobe evdi
```

The `modprobe -r` matters: `initial_device_count` is read only when the module loads. If it says the module is in use, **reboot instead**. The installer does all of this for you.

## "Failed to open /dev/uinput"

`/dev/uinput` is root-only on a stock system. The installer puts a udev rule in place. By hand:

```bash
sudo modprobe uinput
sudo install -Dm644 packaging/60-uscreen-uinput.rules /etc/udev/rules.d/60-uscreen-uinput.rules
sudo udevadm control --reload && sudo udevadm trigger --name-match=uinput
```

## The app keeps opening and closing, or "did not authenticate"

The app is older than the daemon. A session token is required, so install the APK from the same release as the Linux side. The daemon retries delivering the token with a growing interval, so after updating the app it connects within seconds.

## Black screen on the tablet

1. `uscreen status`: is the daemon running?
2. `adb reverse --list`: are ports 8890 and 8891 forwarded?
3. Start the daemon in a terminal with `RUST_LOG=uscreen=debug uscreen start` and look for "Enabling EVDI output" and "Encoder started".
4. Check your display settings: the virtual output may be disabled there.

## Touch or pen land on the wrong screen

The daemon maps the tablet's input devices onto the virtual output. On GNOME it uses GNOME's per-device settings. If it did not stick, restart the daemon with the tablet attached, or assign "UScreen Pro Pen" and "UScreen Pro Touch" to the UScreen Pro output in your desktop's tablet settings.

## The pen takes the cursor from the mouse, or a second cursor stays behind

Both were investigated in experiments 100 to 103: a resting pen is parked after 300 ms, and the pointer is snapped to whole pixels so a software cursor leaves no ghost. If it still happens, run `uscreen debug-dump` right after and attach `~/.local/share/uscreen/pen_dump.txt` to a report.

## The tablet screen keeps turning off while it is plugged into the laptop

This is power, not a software bug. Most laptop USB ports give about 0.5 to 1.5 A, which is less
than a tablet uses while its screen is on and it decodes video. The battery then drains even
though the cable is in, and some tablets turn the screen off to save power.

Measured on 17 December 2026 (record 109): a Galaxy Tab S9 FE+ on the laptop's USB-C port drew
about 1.0 A from its own battery while streaming, and Android reported "USB powered: false". On
Wi-Fi alone it drew about 1.2 A. The owner saw the screen keep turning off over USB on the same
tablet.

What helps:

- **Power the tablet separately.** Use a wall charger, or a USB-C hub with power delivery between
  the laptop and the tablet, so the tablet charges while the cable carries the picture.
- **Turn on Dim when idle** (desktop app, tablet settings, Extended Display mode only). The tablet
  dims after the timeout while the pointer is on the laptop, which saves power. You choose the
  timeout.
- **Use Wi-Fi** with the tablet on its own charger. Then there is no power problem at all. Wi-Fi may
  feel a little less smooth than the cable (see the next entry), though in the owner's own use it
  was fine.

To undo: nothing to undo, this entry only describes hardware limits.

## Wi-Fi is stuttery

It is a fallback. Median latency can match USB but the tail does not (see [Findings](/UScreen-Pro/findings/) and the benchmarks page under Project documents). Use the cable when you can.

## Screenshots of the whole desktop take 5 to 10 seconds

Flameshot's GUI is slow to open, or `gnome-screenshot` takes ages, while a tablet is connected as a second display. The tool is not at fault: the desktop is captured as one picture at the largest display scale of any monitor, and a high-scale virtual display makes that picture huge (a 4320 x 1080 desktop with a 2.5x phone became a 10800 x 2700 PNG). Time grows with the pixel count, about 0.65 s per megapixel. A window or region screenshot stays fast (0.8 s). Lowering the scale of the virtual displays helps (10 s to 6 s in the measurement) at the price of smaller text. Details and numbers: [Findings](/UScreen-Pro/findings/) (record 104).

## After a crash the virtual display never comes back

The compositor-safety guard starts in safe mode after a start that did not end cleanly. Run `uscreen reset-guard`, then restart the daemon.

## The top bar and dock stay on the tablet after Super+P

GNOME's Super+P can make the tablet the main screen, or the only one. UScreen moves the main screen back to the laptop when the tablet disconnects or the daemon stops. To do it at once, while the tablet is still connected, choose **Make laptop the main screen** in the tray menu or the settings window, or run `uscreen display reset-primary` ([what it does](/UScreen-Pro/commands/display/)). If the laptop's screen is off and you cannot reach a terminal there, pressing Super+P again and choosing "Join Displays" or "Built-in Only" also switches it back on.

## The daemon does not start: `status=203/EXEC`

`systemctl --user status uscreen` showing `status=203/EXEC` means systemd could not find the program
it was told to run. The usual cause is a drop-in, `~/.config/systemd/user/uscreen.service.d/override.conf`,
whose `ExecStart=` points at a build in a source folder (`target/release/uscreen`) that was cleaned or
moved. Look at the unit as systemd sees it:

```sh
systemctl --user cat uscreen.service
```

Remove the stale drop-in (or fix the path in it), then reload and start:

```sh
systemctl --user daemon-reload
systemctl --user restart uscreen.service
```

The unit itself runs `~/.local/bin/uscreen --helper ~/.local/bin/evdi_helper start`, which is what
`make update` and the installer put in place.

## Side effects and things to watch (found on 17 December 2026)

What the work in record 107 changed, and what was found along the way that can look like a new bug
later. Each entry says how to recognise it and what to do. Measured on a Samsung SM-X616B and an
Intel Meteor Lake laptop on GNOME 46 (Wayland); other machines may differ.

### Laggy or jumpy stream on the power-saver profile

- **Looks like:** the frame rate drops and the picture trails the laptop.
- **Why:** on `power-saver` the GPU and CPU clock down. With the older ffmpeg path the encode took
  39 to 48 ms a frame and the lag was 76 to 88 ms; Max Performance Mode is not applied on that
  profile. The helper encode (now the default) was measured only on `performance` (34 to 37 ms).
- **Check:** `powerprofilesctl get`. The profile is the owner's choice; UScreen does not change it.

### The stream gets slow while the laptop compiles or is busy

- **Looks like:** frame counter at 37, 16, even 3 fps, and 300 to 550 ms of lag.
- **Why:** two `cargo build --release` runs took the load to 14 and starved the capture and encode.
- **What to do:** `build-all.sh` and `make update` now lower their own priority
  (`USCREEN_BUILD_NICE`, default 10; `0` builds at full speed). For other heavy jobs during use, run
  them with `nice -n 19 ionice -c 3` and fewer jobs (`-j2`).

### The daemon does not start after an update

- `status=203/EXEC`: a stale `override.conf` points at a binary that is gone. See
  [the section above](#the-daemon-does-not-start-status203exec).
- An old installed `uscreen.service` can also carry an `ExecStop=... uscreen stop` line that stops a
  daemon started in the meantime. `make install` copies the current unit; compare with
  `scripts/uscreen.service` if in doubt.

### "Connection refused. Is UScreen running on your PC?" right after restarting background services

- **Looks like:** the tablet shows the message although the daemon runs.
- **Why:** the tablet app always connects to `127.0.0.1` on the tablet and relies on `adb reverse`
  tunnels. Restarting the adb server, or anything that restarts it (on the test laptop, restarting
  the terminal and gateway services did), removes the tunnels. The daemon's watchdog puts them back
  on its next check, about every 6 seconds.
- **Check:** `adb reverse --list` should list `tcp:8890` and `tcp:8891` for the tablet.

### A copy of the mouse arrow stays on the tablet, or the arrow sticks there

- **Looks like:** you move the mouse off the tablet onto the laptop and an arrow stays behind on the
  tablet. Fast and medium moves do it, very slow ones don't. USB and Wi-Fi both do it.
- **Why:** the arrow was drawn into the video picture. With GNOME's normal hardware cursor, hiding the
  arrow when it leaves the tablet changes nothing in the picture, so no new frame is sent and the
  tablet keeps the last one, arrow included. Up to record 112 the fix for this (the tablet draws the
  arrow itself) was only switched on for test runs, never in the installed service.
- **Check:** `journalctl --user -u uscreen | grep "cursor events"`. `off: cursor composited into the
  stream` means the arrow is in the picture; `on: cursor left out of the stream` means the tablet
  draws it.
- **Fix:** builds from record 112 on pick the tablet-drawn arrow by themselves when GNOME uses its
  hardware cursor (log line `Mouse cursor: drawn by the tablet`). On an older build, add
  `Environment=USCREEN_CURSOR_EVENTS=1` in a drop-in under `~/.config/systemd/user/uscreen.service.d/`,
  then `systemctl --user daemon-reload` and `systemctl --user restart uscreen`. Undo: delete the
  drop-in and do the same two commands.
- **Details:** `experiments_and_findings/112_cursor_copy_left_on_the_tablet.md`.

## A screen or a note shows when the cable goes in or out

- **Looks like:** for a moment after plugging in or pulling the cable, the tablet shows a dark
  "Switching connection" screen, or a small "Switched to Wi-Fi" / "Switched to USB" note at the bottom.
- **Why:** the link is moving between USB and Wi-Fi. Since record 113 the tablet tries again after
  0.25 s instead of 2 s, and the setting picks what you see during that short gap.
- **Change it:** tablet app Settings > Connection > "When the connection changes": **Notice**
  (default: picture stays, note for 1.5 s), **Screen** (short switch screen, arrow hidden) or
  **Nothing**.
- **If nothing connects at all** (no cable and no Wi-Fi), "Waiting for UScreen desktop" still shows
  after 1.5 s in every style, with the arrow hidden.
- **Known limit:** the note says USB whenever the cable is plugged in, even if the stream happens to
  run over Wi-Fi.
- **Details:** `experiments_and_findings/113_handover_switch_notice.md`.

## "Connection refused" or "No link to your PC over Wi-Fi yet" without the cable

- **Looks like:** the stream works over USB but stops when the cable comes out.
- **Why:** the tablet app always dials `127.0.0.1:8890/8891` on the tablet, which only exist while the
  laptop has an `adb reverse` tunnel to it. Without the cable that tunnel needs a Wi-Fi adb link. Up
  to record 109, UScreen looked for the tablet's wireless-debugging port with `adb mdns services`,
  which finds nothing on Debian's adb 34, so no Wi-Fi link was ever made.
- **Now:** on Android 11 and newer, UScreen finds the encrypted wireless-debugging port itself (its
  own mDNS query, and over USB the tablet's socket table) and connects to it. It never opens the plain
  `adb tcpip 5555` port. Unplugging moves the stream to Wi-Fi in about 1.3 s, and plugging in moves it
  back (`seamless_handover = true`, the default).
- **Check:** `adb devices` should list the tablet twice: its serial (USB) and `<ip>:<port>` (Wi-Fi).
  If only the serial shows, on the tablet open Settings > Developer options > Wireless debugging,
  turn it on and allow this network ("Always allow on this network").
- **Undo:** `seamless_handover = false` in `~/.config/uscreen/config.toml`, then
  `systemctl --user restart uscreen`. Details: [record 109](/UScreen-Pro/experiments/109-connection-refused-over-wi-fi-secure-wireless-debugging-and-moving-bet/).

### The cursor on the tablet trails the real one by a few milliseconds

- The tablet now draws the pointer itself (no `MUTTER_DEBUG_DISABLE_HW_CURSORS=1`, so no cursor
  trails on the laptop). To look smooth it waits for the next move, which costs about 30 ms: the
  pointer is drawn where the laptop's pointer was about 10 ms before the tablet's refresh.
- **If it feels behind:** lower `DELAY_QUANTILE` (0.9) in `CursorMotion.kt`, at the cost of
  occasional stalls. `SMOOTH = false` in `CursorLayer.kt` turns the smoothing off.
- The old software-cursor flag was removed from `/etc/environment` by the owner (backup
  `/etc/environment.bak-107`). Putting it back brings the cursor trails back.

### HEVC is smoother on paper but adds lag

- `uscreen tune` measured `hevc_vaapi` at 90 fps but about 65 ms of lag, against 28 to 34 ms for
  `h264_vaapi`, because HEVC still goes through ffmpeg and the GPU copy; only H.264 has the
  copy-free helper encode. Keep `h264_vaapi` unless the tablet cannot decode it.

### The 10-bit setting does nothing on Intel

- 10-bit only applies to NVENC HEVC (NVIDIA). On this laptop's VAAPI, HEVC is 8-bit only and H.264
  never streams 10-bit, so a profile with 10-bit on still uses the helper encode. The first version of
  that check refused the helper encode whenever 10-bit was on; it now asks whether 10-bit would
  really be used. The settings app now shows the switch only with NVENC HEVC.

### `config.toml` looks rewritten after every save (fixed, record 131)

- Up to 1.3.0-alpha.1 the log line "Config written" listed changes such as `fps = 60 (was 90)` that
  did not happen: it compared keys of the same name from different sections. It now names the section
  and lists only real changes. Tablet sections can still come back in a different order.

### Building from a second git worktree

- A new worktree has no `android/local.properties` (git-ignored; Gradle stops with "SDK location
  not found") and no `uscreen-pro-gui/node_modules` (`tauri: not found`). Copy the first and run
  `npm ci` (or link the main checkout's folder when its `package-lock.json` is the same).
- The Makefile's `BIN_DIR` breaks on a path with a space (`GITHUB PROJECTS`): a target that uses it
  made two empty folders and removed `target/release/evdi_helper`. `build-all.sh` does not use it.

### A black box behind the dock on the tablet

- Not UScreen: Dash to Dock draws at 85 % opacity, and a dark window behind it shows through. The
  laptop's own screen shows the same.

## The phone or tablet keeps connecting by itself, or you want it to ask first

- **On the device:** while UScreen uses it as a screen, the notification "Second screen for
  <computer>" has a **Disconnect** button. Settings > Connection has the same button and an
  **Auto-connect** switch.
- **Disconnect:** the screen goes away within a few seconds, and the computer won't start it again or
  open the app until you open UScreen on the device yourself.
- **Auto-connect off:** the computer starts nothing; the device shows "Use as a second screen for
  <computer>?" with Connect and Not now. Connect lasts until Disconnect or the next restart of the
  device. The switch lives on the device only.
- **Needs:** host and app from the same build (record 111 or later). An older app is treated as
  before; an older computer can't see the answer, so the app may flash open and shut after Disconnect.
- **Undo:** leave Auto-connect on (the default), and open the app once after a Disconnect. Details:
  [record 111](/UScreen-Pro/experiments/111-the-phone-or-tablet-decides-a-disconnect-button-and-safe-wi-fi-for-old/).

## Old devices (Android 10 and older) over Wi-Fi, and several of them at once

- **What it is:** Android 11 and newer have encrypted, paired wireless debugging, and UScreen only
  uses that on them. Android 10 and older have none, so the only way over Wi-Fi is plain `adb tcpip`:
  an open port on the device that anyone on the same network can connect to while it is open.
  UScreen still allows it, so an old tablet can be put to use, but it is your call, on a network you
  trust.
- **When UScreen uses it:** only when the device itself reports Android 10 or older
  (`ro.build.version.sdk` below 30). If the version can't be read, `uscreen wifi` stops and changes
  nothing; it never guesses "old". The daemon's automatic set-up does the same, and it also needs
  `allow_legacy_fallback = true` in `~/.config/uscreen/config.toml` (off by default).
- **The warning:** the first time an old device is put on Wi-Fi, UScreen shows a desktop
  notification and prints the warning, once per device (remembered as
  `legacy_warning_shown = true` in that device's `[tablets.<serial>]` section).
- **Several old devices:** supported. Each one gets a port of its own on the device (5556, 5557, and
  so on, never 5555), and its address is saved in its own `[tablets.<serial>]` section, so the
  second one does not replace the first. On the laptop nothing clashes either: each connected device
  gets its own slot with its own ports (8890 and 8891 for the first, 8892 and 8893 for the second,
  and so on), its own virtual display and its own capture pipe.
- **A changed address:** when the router gives one device's old address to another device, UScreen
  asks the device for its hardware serial first and only then falls back to the saved address, so
  the new device is not taken for the old one.
- **Close the port:** with the device on the cable, `uscreen wifi --off` forgets its address,
  disconnects it and puts its adb back on USB. Rebooting the device also closes the port.
- **Undo the change itself:** these rules came in with
  [record 111](/UScreen-Pro/experiments/111-the-phone-or-tablet-decides-a-disconnect-button-and-safe-wi-fi-for-old/); reverting that
  commit brings back the earlier behaviour (fixed port 5555 for `uscreen wifi`, one global address).

## The tablet's picture lags and a "Slower picture" note shows

- **What it means:** the tablet's video chip stopped decoding and the app moved to Android's
  software decoder, which runs on the CPU at about 70 ms a frame instead of about 20. The picture
  then runs behind the mouse, sometimes by a second or two.
- **What the app does now:** it tries the chip again after 30 s, then after 1, 2, 4 and 8 minutes,
  then every 10 minutes, and the note goes away by itself once the chip works. A decoder that was
  only rebuilt no longer counts as the chip failing, because the laptop now sends it the setup info
  and a full picture straight away.
- **If it keeps coming back:** restart the tablet. On 18 December 2026 the chip's service on the
  tablet answered "out of memory" even to a fresh app, and only a restart cleared it.
- **What to send with a report:** the tablet's decoder log
  (`adb pull /sdcard/Android/data/<app id>/files/diag/`, no root needed) and the laptop's lines
  `journalctl --user -u uscreen | grep -E "tablet decoder|keyframe|lagged"`. The once-a-minute
  `summary` line counts the decoders built since the tablet booted.
- **Testing it on purpose:** `adb shell setprop debug.uscreen.fake_hw stall` (or `stuck`, or
  `refuse`) makes the chip pretend to fail; `adb shell setprop debug.uscreen.fake_hw ""` stops it.
- **Undo:** the change and its details are in [record 114](/UScreen-Pro/experiments/); reverting that commit brings back the old
  behaviour (software until the app is closed).

## FAQ

**Does it need Wi-Fi or USB tethering?** No. A data cable with USB debugging is enough; Wi-Fi is optional.

**Is it a mirror or an extension?** Extended Display mode is a real second monitor. Touchpad and Stylus modes are not displays.

**Which Android versions?** 8.1 and newer, with a hardware H.264 decoder.

**Does it send anything to the cloud?** No. The only outbound request is the optional daily update check (`check_updates = false` turns it off).

**How do I remove it completely?** The list of files is on [Files and paths](/UScreen-Pro/files-and-paths/); the commands are in `SECURITY.md`.

## Sources

- `docs/troubleshooting.md`, `docs/faq.md`, `SECURITY.md`
- `host/src/cli/doctor/` (what the doctor checks)
- `experiments_and_findings/100_hover_park_and_recorder.md`, `101_click_slop.md`, `102_pen_menu_and_desktop_layer.md`, `103_scanout_capture_dropped.md`, `104_screenshots_slow_with_virtual_displays.md`
- `experiments_and_findings/107_cursor_research_baseline.md` (side effects found on 17 December 2026)
- `experiments_and_findings/114_decoder_fell_back_to_cpu.md` (the tablet falling back to the CPU decoder, 18 December 2026)
