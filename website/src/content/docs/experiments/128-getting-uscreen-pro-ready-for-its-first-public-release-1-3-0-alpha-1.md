---
title: "128 Getting UScreen Pro ready for its first public release, 1.3.0-alpha.1"
sidebar:
  order: 88
  label: "128 Getting UScreen Pro ready for its first public release, "
---

**Date**: 2026-12-24, from 10:12 IST
**Branch**: `alpha/batch2`, cut from `feat/pressure-watchdog` at ebddb6b
**Build**: ebddb6b plus this record's commits
**Verdict**: In progress; see "Done, to do, bugs" at the end.

| Field | Value |
| :-- | :-- |
| **ID** | 128 |
| **Date** | 2026-12-24 (as written in the file) |
| **Build** | `ebddb6b`, `686a829`, `9617c52`, `96a045f` (as written in the file) |
| **Verdict** | In progress; see "Done, to do, bugs" at the end. |
| **Raw results** | Kept in the repository under `experiments_and_findings/128_tools/`; not published. |

## What was tested

Machine: Main laptop (HP, Intel Core Ultra 7 155H, 22 GB RAM, Intel Arc Graphics, Ubuntu 24.04, GNOME Shell 46.0 on Wayland). Tablet: Samsung Galaxy Tab S9 FE (SM-X616B, 2560x1600, 90 Hz, Android API 36), on USB and Wi-Fi adb.

```text
$ uname -a
Linux user 7.0.0-56-generic #56~24.04.1-Ubuntu SMP PREEMPT_DYNAMIC Thu Dec 10 13:49:54 UTC 2 x86_64 x86_64 x86_64 GNU/Linux
$ lscpu | head
Architecture: x86_64; CPU(s): 22; Vendor ID: GenuineIntel; Model name: Intel(R) Core(TM) Ultra 7 155H
$ free -h
Mem: 22Gi total, 13Gi used, 9.7Gi available; Swap: 8.0Gi, 2.9Gi used
$ lspci | grep -i vga
00:02.0 VGA compatible controller: Intel Corporation Meteor Lake-P [Intel Arc Graphics] (rev 08)
```

### The live setup before this run (how to put it back)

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

### Step 1: batch 1 onto the newest code

Done; the port and its one fix are written up in record 127 ("Brought onto alpha/batch2"). Besides that:

- `cargo fmt --all -- --check` failed on the branch as cut (formatting only, in `host/src/capture/supervisor.rs`, `daemon/guard/tests.rs`, `daemon/mod.rs`, `daemon/pressure.rs`, `input/events/`, `net/stream.rs`). Fixed with `cargo fmt --all` in its own commit; no logic changed. Undo: revert that commit.
- Tests after both: host 268 passed, 0 failed, 3 ignored; desktop app 13 passed; Android 73 passed; debug APK builds. Script: `128_tools/checks.sh`.
- `cargo clippy --all-targets` still warns three times (desktop app `collapsible_if`, host `map_or`, one test's field assignment); they are fixed in step 3.

### Step 2: Super+P leaves the laptop without its top bar



### What happens, seen on this laptop

- Normal layout: `eDP-1` primary at 0,0 (1920x1080), the tablet's `DVI-I-1` (EDID vendor `USC`, serial `0x00000001`) to its right, not primary.
- Super+P twice ("External only") makes `DVI-I-1` the primary monitor and switches `eDP-1` off. It stays so: the daemon never set or restored the main screen. With `keep_alive = true` (the setup here) the virtual display also stays after the tablet is unplugged, so the only screen that is on can be one nobody can see.
- Read in the Mutter 46.2 source: Super+P applies a temporary layout (never written to `monitors.xml`); "Join Displays" keeps whichever monitor is primary at that moment.
- **My mistake while reproducing it (10:38 IST):** I pressed Super+P on the live desktop, on the wrong assumption that nobody was at the laptop, and its screen went off while Harsh was using it. Restored at 10:40:36. Every later layout test is agreed with Harsh first and has a safety timer.


## Result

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
- The runs on the real tablet are in "The second test window" below.

### The first test window, and the kill (22:06 to 22:12 IST)

Harsh agreed to a test window ("Yes, start now", 22:04 IST). What ran:

1. `128_tools/measure.sh` on the live 686a829 build, 22:06 to 22:08 (load 3.9, 18 `claude` processes, an `rclone` sync using about one core). Median of three runs: capture to screen p50 72.8 ms, p95 94.5 ms. This baseline is repeated in the second window.
2. The new unit file was copied to `~/.config/systemd/user/` and `daemon-reload` run (no restart).
3. `./build-all.sh` built the APK (`dist/uscreen-vea60003.apk`, stamp ea60003), helper, daemon, menu and desktop app, then at step `[4/4]` **killed this agent session with SIGKILL** at about 22:12. Nothing had been deployed: `~/.local/bin` kept the old build, the running service and the screens were unchanged.

Commits at that point: 9617c52 (test scripts), 96a045f and ea60003 (how `measure.sh` handles the work-queue flag).

**Cause:** `build-all.sh` ran `pkill -f` and `pkill -9 -f` with the desktop app's name. `-f` searches the whole command line of every process, and the session had been started with its task text as an argument, which contains that name. (Duet found this; the kernel log had no out-of-memory kill.)

**Fix (ac61875):** `pkill -x` with the exact process name (15 characters, which fits the kernel's limit). `scripts/rca56_guarded_test.sh` had the same risk for the display helper and `ffmpeg`: now `-x`, and an `ffmpeg` pattern anchored on the program name. `128_tools/killcheck.sh`: the four patterns match stand-in processes and not a decoy whose command line only mentions the names (PASS). Undo: revert ac61875.

### The second test window (22:45 to 23:18 IST)

Harsh asked for it again (at 22:40, whether the test was done). Load while measuring was 3.3 to 9.1, with 20 `claude` processes and two other queue runs building and testing, so the numbers are taken under load; old and new builds were measured within a few minutes of each other. Raw output: `128_tools/results/`.

### The tablet was on its software decoder

At 21:46 IST the tablet's hardware H.264 decoder (`c2.exynos`) stopped taking input ("gave no input buffer for 200 ms" three times in 20 s, twice over), and the app moved to Android's software decoder. It was still there at 22:53, decoding in about 47 ms instead of 15 and showing "Slower picture: the video chip stopped, trying it again". **Both baselines of the old build above (22:06 and 22:47) were therefore taken on the software decoder** and do not describe the old build's normal speed. The old build was measured again from the backup copy (a transient unit, with the old app freshly started).

### Latency and cursor (`measure.sh`, median of three 10 s runs)

| Build, tablet decoder | Capture to screen p50 / p95 | Encode to screen p50 | Sparse motion p50 / p95 | Load |
| :--- | :-: | :-: | :-: | :-: |
| 686a829, software (22:06) | 72.8 / 94.5 ms | 52.7 ms | 61.7 / 86.1 ms | 3.9 |
| 686a829, software (22:47) | 74.0 / 97.5 ms | 53.0 ms | 80.4 / 321.7 ms | 7.8 |
| 45bf02d (new), hardware (22:54) | 29.4 / 43.2 ms | 22.3 ms | 32.3 / 51.1 ms | 3.3 to 6.9 |
| 686a829, hardware (22:57) | 27.6 / 41.9 ms | 21.8 ms | 35.7 / 54.1 ms | 6.4 to 8.6 |

Cursor during `sweep2.py 16 4` (the tablet's own 5 s statistics, windows with the pointer moving all the time): gap between moves on arrival, p50 15.8 to 16.5 ms new and 16.6 to 24.3 ms old; the new build moved the pointer on 441 and 442 of about 450 refreshes in its two clean windows, the old on 439 of 453 in its best. No worse. Moving across the screen edge was not timed on its own; the change does not touch the cursor path, and Harsh's eye is the check.

**Verdict: the new build is as fast as the old one.** The differences between the last two rows are within the spread between runs.

### Idle frame rate (asked by Harsh: "used to idle around 90, now 60, sometimes 30")

`idlefps.sh`, 40 s, no input from the test. The tablet's screen was not a still picture (the desktop on it was changing), so "new pictures" differs between rows.

| Build, tablet decoder | Load | Frames shown/s | New pictures/s | All cores busy | Helper CPU (nice 5) | Render GPU busy, clock |
| :--- | :-: | :-: | :-: | :-: | :-: | :-: |
| 686a829 (18 Dec), software, 22:50 | 9.1 | 55.4 | 10.8 | 34% | 20% of a core | 99%, 400 MHz |
| 45bf02d (new), hardware, 22:53 | 3.4 | 49.4 | 29.4 | 9% | 12% | 82%, 550 MHz |
| 686a829 (18 Dec), hardware, 22:56 | 6.4 | 48.4 | 29.5 | 13% | 13% | 90%, 450 MHz |

Taken again after the other runs eased off (25 Dec; the load fell to 1.98 at 00:09:44, then another run's build started, so it did not stay under 2):

| Build, tablet decoder, fps setting | Load | Frames shown/s | New pictures/s | All cores busy | Helper CPU (nice 5) | Render GPU busy, clock |
| :--- | :-: | :-: | :-: | :-: | :-: | :-: |
| 45bf02d, hardware, 60, 00:10 | 2.7 | 50.6 | 19.2 | 10% | 12% | 94%, 450 MHz |
| 686a829 (18 Dec), hardware, 60, 00:12 (`oldidle.sh`) | 3.1 | 51.4 | 38.8 | 8% | 13% | 99%, 400 MHz |
| 45bf02d, hardware, **90**, 00:14 | 2.9 | 74.6 | 33.8 | 8% | 16% | 90%, 600 MHz |

- **Why about 60 and not 90:** the stream had run at 60 Hz since 21 Dec 19:43. The daemon's log then says `Config written: fps = 60 (was 90)`, together with `wifi_address = ""` and `stylus_style = "auto"`; the log does not say who wrote it. 90 Hz runs are in the journal for 17 and 18 Dec (2560x1600 and 1472x920). A saved setting, not a code change.
- **Set back to 90 at 00:12** (Harsh asked): service stopped, `fps = 90` in `~/.config/uscreen/config.toml`, service started. The tablet came back on 1472x920@90 with its hardware decoder (`c2.exynos`, tier 0, decode 13 to 15 ms, no stall since), layout unchanged (`eDP-1` primary). No other setting changed (the daemon rewrote the file in another key order). Capture to screen on the daemon's own line: 25.5 ms, p95 31.8 (28.5 and 43.1 at 60 before). Undo: set `fps = 60` with the service stopped; the old file is in `~/.local/share/uscreen-backups/before-fps90-20261225/`.
- **Why the rate is below the setting with no input:** something on the tablet's screen was changing. A frame that follows a desktop change holds the next repeat frame back by 1.5 frame times (`host/evdi/helper_writer.h`, after the write), so a screen changing 15 to 50 times a second gets fewer frames than a still one. Median per 5 s window in the daemon's log:

| Desktop changes | 60 setting (24 to 25 Dec, 912 windows) | 90 setting (18 Dec afternoon, 1190 windows) | 90 setting (25 Dec, 21 windows) |
| :--- | :-: | :-: | :-: |
| still (under 2/s) | 58.8 | 89.6 | no window |
| 2 to 15/s | 55.6 | 84.8 | no window |
| 15 to 50/s | 48.6 | 67.0 | 74.6 |
| over 50/s | 56.2 (3 windows) | 86.8 | no window |

  So "idles around 90" is what a still screen gives at the 90 setting, and both builds pace the same way: **no regression**, and nothing was changed in the code. An earlier draft of this record blamed an "85% floor"; that 85% is the shortest gap allowed between two new frames, not an idle rate.
- **"Sometimes 30":** not reproduced. The software decoder is the likely way to get there.

### Super+P and the main screen, on the real desktop (`superp.sh`, `mon.py`)

| Path | Result | What acted |
| :--- | :--- | :--- |
| Super+P, then `systemctl --user stop uscreen` | PASS, 4.3 s after Super+P | the shutdown handler, 74 ms after "Shutting down" |
| Super+P, then `SIGKILL` of the daemon | PASS, 0.8 s | `ExecStopPost`; systemd restarted the daemon 3 s later |
| Super+P, then USB unplug (Wi-Fi address blocked, 35 s) | PASS, 3.0 s after the disconnect | the display-gate watcher; the virtual display was kept (`keep_alive`), so nothing else would have |
| Unplug with the tablet not the main screen | PASS: layout unchanged, nothing moved | |
| Tablet made main screen, then the tray's "Make laptop the main screen" (clicked over D-Bus, `trayclick.py`) | PASS | |
| Tablet made main screen, then `uscreen display reset-primary`, twice | PASS; the second time "Nothing to change." | |
| Super+P, then a Wi-Fi drop | **NOT RUN** | the laptop and the tablet could not reach each other over Wi-Fi (no TCP to either adb port, ping lost both ways, same subnet). This path goes through the same display gate as the unplug |
| The settings window's button | **NOT RUN** | same command; its pop-up showed the command's log line (fixed in f7e59d5, with a unit test; the installed desktop app is from before that fix) |

Also not verified: the app-lock extension's change (GNOME loads extension code at the next login; this laptop was not logged out).

### Other things seen in the window

- **First-run note on the tablet:** "Open GitHub" opened `github.com/harshp2008/UScreen-Pro` in the tablet's browser. (Checked after resetting the new app's data, since the note shows once. My first tap came after the note had already gone, and reached the laptop as a touch near the bottom left of the tablet's screen.)
- **`build-all.sh` left the shared build lock held** (fixed in 9212c89): it was run under `flock`, and the desktop app it reopened inherited the lock, so other runs' builds waited on it from 22:50 to 23:16. The script now closes other file handles before starting the app; `128_tools/lockcheck.sh` shows the old way holding the lock and the new way freeing it.

### Found, not changed

- **The app's return from the software decoder never worked that evening:** 9 retries (after 30 s, then longer, up to every 600 s), 9 failures, each within a second of creating the hardware decoder; restarting the app got the hardware decoder back at once. A retry gives up after one 200 ms wait (a normal start allows three in 20 s), but the freshly started app did not wait even once, so something left over in the running process is suspected and not shown. Not changed without a way to reproduce it. Workaround: close and reopen the tablet app. Events: `128_tools/results/tablet-decoder-fallback.txt`.
- **After the upgrade the new tablet app was not opened:** the daemon tried to launch it while its install was still queued ("Could not launch the app"), and the old app stayed in front. For step 4.
- **The daemon starts `adb connect` to an unreachable saved Wi-Fi address again and again**, each hanging about two minutes (up to 6 at once that evening).

### State left

New build 45bf02d installed on the laptop (`build-all.sh`) and as `com.harshp2008.uscreenpro` on the tablet, streaming over USB; `uscreen.service` active with the new unit file. The old `com.uscreen` app is still installed (stopped). Layout: `eDP-1` primary, the tablet to its right. Tablet adb back to USB only. `config.toml` unchanged by the window; afterwards only `fps` was set to 90 (above). To go back to the old build: the commands in "The live setup before this run".

### Step 3: version 1.3.0-alpha.1 and the package name



### Decisions, and how to undo each

| Decision | Example | Undo |
| :--- | :--- | :--- |
| One version everywhere, written by `scripts/update-release-metadata.sh`, which now takes `X.Y.Z-alpha.N` and covers the Makefile, the three `Cargo.toml`, `tauri.conf.json`, `package.json`, the tablet app, `CITATION.cff` and the packaging | `--check 1.3.0-alpha.1 2026-12-25` passes | run it with another version |
| deb and rpm spell it `1.3.0~alpha.1`, Arch `1.3.0alpha1` with `_tagver` for the source address | all three sort it above 1.2.20 and below 1.3.0 | the script |
| The tablet app's `versionName` is `1.3.0-alpha.1+<commit>`, `versionCode` 23; the daemon compares the part after `+` | `1.3.0-alpha.1+ae16958` against daemon `ae16958` | `versionName = gitVersionString` in `build.gradle.kts` |
| Packages are called `uscreen-pro`, with Conflicts and Replaces (rpm: Obsoletes below 1.3.0) on `uscreen`. **The program keeps the name `uscreen`**: the only clash is with that other package, which Conflicts covers, and the service, config and scripts all use the name | installing `uscreen-pro` removes `uscreen` | the three package files |
| Release files: `uscreen-pro-<v>-linux-x86_64.tar.gz`, `uscreen-pro_<v>_amd64.deb`, `uscreen-pro-<v>-1.x86_64.rpm`, `uscreen-pro-<v>-PKGBUILD.tar.gz`, `uscreen-pro-<v>.apk`. File names keep the `-`: GitHub rewrites `~` in names | | `build-packages.sh`, `publish-release.sh` |
| The deb, rpm and tarball carry the tablet app, and the desktop app has it inside: the app is built first | the daemon can install it after `apt install` | `build-release.sh` |
| The GNOME extension lists 45, 46 and 47 only (42 to 44 cannot load an ES module) | | `metadata.json` and `compat/versions.js` |
| `publish-release.sh` makes a draft, checks every file is attached whole, then publishes; `-` in the version means prerelease; it uses `gh` | `DRAFT=1` stops at the draft | the script |

### Faults found and fixed on the way (all would have broken the release)

- No package declared **WebKitGTK**, which the desktop app needs: it would not have started after a clean install.
- `PKGBUILD` changed into `UScreen-<version>`, the repository's old name, and compiled the helper without the ffmpeg libraries it now uses.
- `publish-release.sh` looked for a literal `versionName` that the app has not had for a long time, so it could never pass.
- A release's desktop app was built before any APK existed, so it carried none; `install.sh` did not copy the tarball's `uscreen.apk`.

### Tested

- Host tests 279 passed, 0 failed, 4 ignored; desktop app 14 passed; Android unit tests and debug build pass; `aapt2` reports `versionCode='23'` and `versionName='1.3.0-alpha.1+ae16958-dirty'` for the uncommitted build.
- Clippy: 0 warnings (three older ones fixed: `pairing.rs`, `net/adb/display.rs`, a test in `capture/helper.rs`); `cargo fmt` clean.
- Installer tests 60 passed, 0 failed; shellcheck passes; extension version lists agree; settings parity 0 differences.
- Ordering: `dpkg --compare-versions`, `vercmp` (archlinux container), `rpm.vercmp` (fedora:41 container).

**Not yet verified** (step 6): a real release build, and installing each package.

**For step 6**: there is no release signing key on this laptop; the "Protect release tags" rule blocks creating `v*` tags with no bypass; `main` requires linear history (squash or rebase, undone with `git revert <sha>`); there is no release workflow in CI, so publishing is `make publish`; `build-release.sh` compiles the helper **without** its built-in encoder, which needs measuring; it builds on Debian 12 (glibc 2.36) while the install page says Ubuntu 22.04 (2.35) works.

### Done, to do, bugs

**Done**: step 1. Step 2 (Super+P), except the Wi-Fi-drop path on hardware. Step 3.

**To do**: steps 4 (first-run path on the tablet: pen, touch, Wi-Fi, handover; rebuild the desktop app with f7e59d5), 5 (side by side), 6 (release).

**Bugs found**: record 111's consent question went to the old app ID after batch 1's rename (fixed in step 1). Super+P (fixed, step 2). `build-all.sh`: kill by pattern (ac61875) and the held lock (9212c89), both fixed. Open: the tablet app's return to the hardware decoder; the new app not opened after the upgrade; hanging `adb connect` calls.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/128_first_alpha_release_run.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/128_first_alpha_release_run.md)
