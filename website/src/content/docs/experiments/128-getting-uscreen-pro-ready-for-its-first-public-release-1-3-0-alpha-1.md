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
| **Build** | `ebddb6b`, `686a829` (as written in the file) |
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

### Done, to do, bugs

**Done**: step 1.

**To do**: steps 2 (Super+P), 3 (version and package names), 4 (new app on the tablet), 5 (side by side), 6 (release).

**Bugs found**: record 111's consent question went to the old app ID after batch 1's rename (fixed in step 1).


## Result

not recorded as a separate section; see What was tested.

## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/128_first_alpha_release_run.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/128_first_alpha_release_run.md)
