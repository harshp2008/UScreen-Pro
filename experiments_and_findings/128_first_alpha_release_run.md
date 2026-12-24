# Experiment & Finding 128: Getting UScreen Pro ready for its first public release, 1.3.0-alpha.1

**Date**: 2026-12-24, from 10:12 IST
**Branch**: `alpha/batch2`, cut from `feat/pressure-watchdog` at ebddb6b
**Build**: ebddb6b plus this record's commits
**Verdict**: In progress; see "Done, to do, bugs" at the end.

Machine: Main laptop (HP, Intel Core Ultra 7 155H, 22 GB RAM, Intel Arc Graphics, Ubuntu 24.04, GNOME Shell 46.0 on Wayland). Tablet: Samsung Galaxy Tab S9 FE (SM-X616B, 2560x1600, 90 Hz, Android API 36), on USB and Wi-Fi adb.

```text
$ uname -a
Linux harsh 7.0.0-56-generic #56~24.04.1-Ubuntu SMP PREEMPT_DYNAMIC Thu Dec 10 13:49:54 UTC 2 x86_64 x86_64 x86_64 GNU/Linux
$ lscpu | head
Architecture: x86_64; CPU(s): 22; Vendor ID: GenuineIntel; Model name: Intel(R) Core(TM) Ultra 7 155H
$ free -h
Mem: 22Gi total, 13Gi used, 9.7Gi available; Swap: 8.0Gi, 2.9Gi used
$ lspci | grep -i vga
00:02.0 VGA compatible controller: Intel Corporation Meteor Lake-P [Intel Arc Graphics] (rev 08)
```

## The live setup before this run (how to put it back)

Recorded at 10:12 to 10:40 IST, before anything live was changed.

- `systemctl --user cat uscreen.service`: `~/.config/systemd/user/uscreen.service` (`ExecStart=%h/.local/bin/uscreen --helper %h/.local/bin/evdi_helper start`, `Nice=5`, `CPUWeight=50`, `OOMScoreAdjust=300`, `Restart=on-failure`, no `ExecStop`) with the drop-in `uscreen.service.d/10-compositor-safety.conf`. Active and enabled.
- `~/.local/bin/uscreen --version`: `uscreen 686a829`.
- `adb shell dumpsys package com.uscreen`: `versionName=686a829`, `versionCode=22`. No device admin registered for it.
- Config: h264_vaapi, 1472x920, fps 60 in the file (the tablet's profile has `max_refresh_hz = 90`), quality 24, `max_performance_mode = true`.
- Copy of the binaries, unit files, config, `monitors.xml` and the APK pulled from the tablet (identical to `~/.local/share/uscreen/app-debug.apk`): `~/.local/share/uscreen-backups/before-alpha2-20261224/` with `SHA256SUMS`.

Put it back with:

```sh
B=~/.local/share/uscreen-backups/before-alpha2-20261224
systemctl --user stop uscreen
cp $B/uscreen $B/evdi_helper $B/uscreen-pro-gui $B/uscreen-menu ~/.local/bin/
cp $B/app-debug.apk ~/.local/share/uscreen/
cp $B/uscreen.service ~/.config/systemd/user/ && cp -r $B/uscreen.service.d ~/.config/systemd/user/
cp $B/config.toml ~/.config/uscreen/
systemctl --user daemon-reload && systemctl --user start uscreen
adb -s <serial> install -r $B/com.uscreen-on-tablet.apk   # only if the old app was removed
```

## Step 1: batch 1 onto the newest code

Done; the port and its one fix are written up in record 127 ("Brought onto alpha/batch2"). Besides that:

- `cargo fmt --all -- --check` failed on the branch as cut (formatting only, in `host/src/capture/supervisor.rs`, `daemon/guard/tests.rs`, `daemon/mod.rs`, `daemon/pressure.rs`, `input/events/`, `net/stream.rs`). Fixed with `cargo fmt --all` in its own commit; no logic changed. Undo: revert that commit.
- Tests after both: host 268 passed, 0 failed, 3 ignored; desktop app 13 passed; Android 73 passed; debug APK builds. Script: `128_tools/checks.sh`.
- `cargo clippy --all-targets` still warns three times (desktop app `collapsible_if`, host `map_or`, one test's field assignment); they are fixed in step 3.

## Step 2: Super+P leaves the laptop without its top bar

### What happens, seen on this laptop

- Normal layout: `eDP-1` primary at 0,0 (1920x1080), the tablet's `DVI-I-1` (EDID vendor `USC`, serial `0x00000001`) to its right, not primary.
- Super+P twice ("External only") makes `DVI-I-1` the primary monitor and switches `eDP-1` off. It stays so: the daemon never set or restored the main screen. With `keep_alive = true` (the setup here) the virtual display also stays after the tablet is unplugged, so the only screen that is on can be one nobody can see.
- Read in the Mutter 46.2 source: Super+P applies a temporary layout (never written to `monitors.xml`); "Join Displays" keeps whichever monitor is primary at that moment.
- **My mistake while reproducing it (10:38 IST):** I pressed Super+P on the live desktop, on the wrong assumption that nobody was at the laptop, and its screen went off while Harsh was using it. Restored at 10:40:36. Every later layout test is agreed with Harsh first and has a safety timer.

### What changed

- `host/src/desktop/gnome/primary.rs`: plans and applies a temporary layout that gives the built-in panel the main role again, switching it on if it is off (not with the lid closed). Screens are told apart by connector: a UScreen screen has EDID vendor `USC`, its slot is the serial.
- `host/src/daemon/main_screen.rs`: 3 s after a tablet's display gate closes (unplug, Wi-Fi drop, pause, unpair, a mode without a screen), and when the daemon stops, the main screen moves back if the tablet holds it. A cable wiggled for under 3 s changes nothing.
- Both service units: `ExecStopPost=-… display reset-primary --if-tablet`, for a crash or kill.
- `uscreen display reset-primary [--if-tablet]`, a tray item and a settings button, "Make laptop the main screen".
- The pointer watcher and the app-lock extension no longer take the tablet to be "the monitor that is not primary".
- `scale.rs`: a monitor that is off no longer makes the whole Mutter state unreadable (it has no current mode; its preferred one is used).

Example: with the tablet as the only screen, `systemctl --user stop uscreen` now ends with the laptop panel on, at 0,0, primary, and the tablet's screen to its right.

Undo: revert 329afd7 (and remove the `ExecStopPost` line from `~/.config/systemd/user/uscreen.service`, then `systemctl --user daemon-reload`).

### Tested so far

- Host tests 279 passed, 0 failed, 4 ignored (11 of the passing ones are new, for the planner and tablet detection); desktop app 13 passed; Android build and unit tests pass; clippy has only the three older warnings.
- `128_tools/headless.sh`: a private headless Mutter 46 with two virtual monitors accepted both planned layouts (tablet primary; "External only").
- `uscreen display reset-primary` on the normal live layout: "Nothing to change."
- The runs on the real tablet are below.

## The first test window, and the kill (22:06 to 22:12 IST)

Harsh agreed to a test window ("Yes, start now", 22:04 IST). What ran:

1. `128_tools/measure.sh` on the live 686a829 build, 22:06 to 22:08 (load 3.9, 18 `claude` processes, an `rclone` sync using about one core). Median of three runs: capture to screen p50 72.8 ms, p95 94.5 ms. This baseline is repeated in the second window.
2. The new unit file was copied to `~/.config/systemd/user/` and `daemon-reload` run (no restart).
3. `./build-all.sh` built the APK (`dist/uscreen-vea60003.apk`, stamp ea60003), helper, daemon, menu and desktop app, then at step `[4/4]` **killed this agent session with SIGKILL** at about 22:12. Nothing had been deployed: `~/.local/bin` kept the old build, the running service and the screens were unchanged.

Commits at that point: 9617c52 (test scripts), 96a045f and ea60003 (how `measure.sh` handles the work-queue flag).

**Cause:** `build-all.sh` ran `pkill -f` and `pkill -9 -f` with the desktop app's name. `-f` searches the whole command line of every process, and the session had been started with its task text as an argument, which contains that name. (Duet found this; the kernel log had no out-of-memory kill.)

**Fix (ac61875):** `pkill -x` with the exact process name (15 characters, which fits the kernel's limit). `scripts/rca56_guarded_test.sh` had the same risk for the display helper and `ffmpeg`: now `-x`, and an `ffmpeg` pattern anchored on the program name. `128_tools/killcheck.sh`: the four patterns match stand-in processes and not a decoy whose command line only mentions the names (PASS). Undo: revert ac61875.

## Done, to do, bugs

**Done**: step 1.

**To do**: steps 2 (Super+P), 3 (version and package names), 4 (new app on the tablet), 5 (side by side), 6 (release).

**Bugs found**: record 111's consent question went to the old app ID after batch 1's rename (fixed in step 1).
