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

Open an issue with the output of `uscreen doctor` and the daemon log, or ask in
[Discussions](https://github.com/majmichu1/UScreen/discussions).

## Side effects found on 17 December 2026

The list of side effects and things to watch from record 107 (power-saver lag, builds starving the
stream, a stale service file, adb tunnels lost when the adb server restarts, the tablet cursor's
30 ms wait, HEVC lag, 10-bit only on NVIDIA, `config.toml` reordering, building from a second
worktree) is on the website's Troubleshooting page, section "Side effects and things to watch", and
in `experiments_and_findings/107_cursor_research_baseline.md`.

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

