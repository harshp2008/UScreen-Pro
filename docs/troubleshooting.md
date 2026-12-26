<!--
  docs/troubleshooting.md: symptoms, causes and fixes for the problems users hit most.
  Owns the fixes; the installer and doctor output they refer to are produced by scripts/install.sh and 'uscreen doctor'.
-->
# Troubleshooting

Run `uscreen doctor` first. It checks the kernel modules, `/dev/uinput`
permissions, tools, orphaned processes, the tablet over adb, the negotiated
display mode, the tablet's codec support, colour settings and the config
file, and prints the fix for each problem it finds.

## "Failed to start helper" / "evdi-helper exited prematurely"

No EVDI device exists and creating one needs root. Check
`cat /sys/devices/evdi/count`; if it says 0:

```bash
# for this boot
echo 1 | sudo tee /sys/devices/evdi/add
# for every boot
echo 'options evdi initial_device_count=2' | sudo tee /etc/modprobe.d/uscreen-evdi.conf
sudo modprobe -r evdi && sudo modprobe evdi
```

The `modprobe -r` matters: `initial_device_count` is only read when the
module loads. If `modprobe -r` says the module is in use, reboot instead.

## "Failed to open /dev/uinput"

`/dev/uinput` is root-only on a stock system. The installer and the packages
put a udev rule in place; if you installed another way:

```bash
sudo modprobe uinput
sudo install -Dm644 packaging/60-uscreen-uinput.rules /etc/udev/rules.d/60-uscreen-uinput.rules
sudo udevadm control --reload && sudo udevadm trigger --name-match=uinput
```

## The app keeps opening and closing / "did not authenticate"

The app is older than the daemon. Since 1.1.0 a session token is required;
install the APK from the same release as the Linux side. The daemon retries
delivering the token with an increasing interval, so after updating the app
it connects within seconds without re-plugging.

## Black screen on the tablet

1. `uscreen status` — is the daemon running?
2. `adb reverse --list` — are ports 8890/8891 forwarded?
3. `RUST_LOG=uscreen=debug uscreen start` in a terminal and watch for
   "Enabling EVDI output" and "Encoder started".
4. Check the display settings: the virtual output may be disabled there.

## Touch or pen land on the wrong screen

The daemon maps the input devices onto the virtual output through KWin's
D-Bus interface. If it did not stick (log says "Mapped ... to output"), restart
the daemon with the tablet attached. On non-KDE desktops mapping is not done;
use your desktop's tablet settings to assign "UScreen Pen" to the UScreen
output.

## The on-screen keyboard pops up

The daemon turns KDE's virtual keyboard off while it runs and restores the
setting on exit. If it stays off after a crash, run the daemon once more and
stop it normally, or set it back in System Settings → Virtual Keyboard.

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

It is a fallback. Median latency matches USB, but the tail does not — see
[benchmarks.md](benchmarks.md). Use the cable when you can.

## `GLIBC_2.43' not found`

You have binaries from a release before 1.1.0. Current releases are built
against Debian 12's glibc and run on anything since; update.

## Screenshots of the whole desktop take 5 to 10 seconds

Flameshot's GUI is slow to open, or `gnome-screenshot` takes ages, while a tablet is connected as a second display. The tool is not at fault: the desktop is captured as one picture at the largest display scale of any monitor, and a high-scale virtual display makes that picture huge (a 4320 x 1080 desktop with a 2.5x phone became a 10800 x 2700 PNG). Time grows with the pixel count, about 0.65 s per megapixel. A window or region screenshot stays fast (0.8 s). Lowering the scale of the virtual displays helps (10 s to 6 s in the measurement) at the price of smaller text. Details and numbers: `experiments_and_findings/104_screenshots_slow_with_virtual_displays.md`.

## Two EVDI devices, wrong one used

With `max_tablets = 1` the helper picks any free EVDI card. That is fine; the
number is not meaningful.

## Getting more help

Open an [issue](https://github.com/harshp2008/UScreen-Pro/issues) with the output of
`uscreen doctor` and the daemon log.

## Side effects found on 17 December 2026

The list of side effects and things to watch from record 107 (power-saver lag, builds starving the
stream, a stale service file, adb tunnels lost when the adb server restarts, the tablet cursor's
30 ms wait, HEVC lag, 10-bit only on NVIDIA, `config.toml` reordering, building from a second
worktree) is on the website's Troubleshooting page, section "Side effects and things to watch", and
in `experiments_and_findings/107_cursor_research_baseline.md`.

## A copy of the mouse arrow stays on the tablet, or the arrow sticks there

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
  `systemctl --user restart uscreen`. Details: [record 109](../experiments_and_findings/109_secure_wifi_and_seamless_handover.md).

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
  [record 111](../experiments_and_findings/111_device_consent_and_old_devices.md).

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
  [record 111](../experiments_and_findings/111_device_consent_and_old_devices.md); reverting that
  commit brings back the earlier behaviour (fixed port 5555 for `uscreen wifi`, one global address).

## The tablet's picture lags and a "Slower picture" note shows

- **What it means:** the tablet's video chip stopped decoding and the app moved to Android's
  software decoder, which runs on the CPU at about 70 ms a frame instead of about 20. The picture
  then runs behind the mouse, sometimes by a second or two.
- **What the app does now (record 135):** it tries the chip again after 30 s, then after 1 and
  2 minutes, then every 2 minutes. The note shows only while the picture on screen comes from the
  software decoder, and goes away by itself as soon as the chip has shown 30 frames in a row (about
  a third of a second). A chip that is only slow (on 25 and 26 December it got slower over a laptop
  session of 6 to 10 hours) is kept: only a wait of over 1 s for the chip counts as it stopping.
- **If it keeps coming back:** restart UScreen on the laptop (`systemctl --user restart uscreen`):
  on 26 December that cleared a chip slowed by a long session at once (record 135). If that does
  not help, restart the tablet: on 18 December 2026 the chip's service on the tablet answered "out
  of memory" even to a fresh app, and only a restart cleared it.
- **What to send with a report:** the tablet's decoder log
  (`adb pull /sdcard/Android/data/<app id>/files/diag/`, no root needed) and the laptop's lines
  `journalctl --user -u uscreen | grep -E "tablet decoder|keyframe|lagged"`. The once-a-minute
  `summary` line counts the decoders built since the tablet booted.
- **Testing it on purpose:** `adb shell setprop debug.uscreen.fake_hw stall` (or `stuck`, or
  `refuse`) makes the chip pretend to fail; `slow300` makes it hold back for 300 ms once a second, as
  a slowed chip does; `pts50000` starts the timestamps 50,000 s on, as after a long session.
  `adb shell setprop debug.uscreen.fake_hw ""` stops it.
- **Undo:** the changes and their details are in [record 114](../experiments_and_findings/114_decoder_fell_back_to_cpu.md) and [record 135](../experiments_and_findings/135_tablet_video_chip_stops.md), each with what to revert.
