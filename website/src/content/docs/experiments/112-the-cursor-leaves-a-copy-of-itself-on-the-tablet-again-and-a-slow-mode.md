---
title: "112 The cursor leaves a copy of itself on the tablet again, and a slow mode switch"
sidebar:
  order: 73
  label: "112 The cursor leaves a copy of itself on the tablet again, "
---

Date: 18 December 2026, 00:29 to 00:45 IST. Machine: Main laptop (HP Laptop 15, GNOME 46 Wayland).
Branch `fix/tablet-cursor-default` (off `feat/seamless-handover` at `68bf18e`), not pushed.
Status: cause MEASURED from the logs and the process environment; fix built and unit-tested;
installed and tried on the tablet 18 Dec (see Install and test below).

| Field | Value |
| :-- | :-- |
| **ID** | 112 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner reported (18 Dec, 00:29 IST)

- On USB (tablet on the cable) and on Wi-Fi, the mouse leaves a copy of itself on the tablet.
- Moving the mouse quickly from the tablet to the laptop leaves the arrow stuck on the tablet.
- On Wi-Fi it happens at medium speed almost every time; very slow moves are fine.
- It was fixed before ("feels like a native display", record 107, build zc1) and is back.
- Switching modes in the tray's quick list took much longer than usual, then sorted itself out.

### What is installed (checked 00:29 IST)

| Part | Version | Installed at |
| :-- | :-- | :-- |
| Laptop daemon `~/.local/bin/uscreen` | `70c4672` (record 109) | 17 Dec 21:54:30 |
| Tablet app (SM-X616B) | `70c4672`, versionCode 22 | 17 Dec 21:55:04 |

Records 110 and 111 are built but NOT installed, so they cannot be the cause.


## Result

### Finding 1: the tablet-drawn cursor was never switched on in the installed service (MEASURED)

Build zc1, the one Harsh called "like a native display" with no artifacts, ran as a test unit with
two settings in its environment (record 107, round 4):

    systemd-run --user --unit=uscreen-zc1 --setenv=USCREEN_CURSOR_EVENTS=1 --setenv=USCREEN_HELPER_ENCODE=1 ...

`USCREEN_CURSOR_EVENTS=1` is the tablet-drawn cursor: the laptop sends only the arrow's position and
picture, and the tablet draws it on top of the video. Round 6 made the second setting (copy-free
encoding) the default so an install would keep it, but not the first. The real service
(`uscreen.service`) has no environment of its own, and the helper's log since the 17:12 and 21:54
installs says:

    [evdi-helper] cursor events off: cursor composited into the stream (default)

So the installed build burns the arrow into the picture. GNOME now uses its normal hardware cursor
(the `MUTTER_DEBUG_DISABLE_HW_CURSORS` flag was removed on 17 Dec, 11:15; checked again: absent from
gnome-shell's environment, pid 6616). With a hardware cursor, hiding the arrow when the pointer
leaves the tablet changes only the cursor plane, not the picture, so the compositor sends no new
frame. The helper log shows exactly that: `0.0 grabs/s` for long stretches while the encoder keeps
re-sending the last frame about 90 times a second. Whatever that last frame showed, the arrow
included, stays on the tablet until something else on the tablet's screen changes.

The boundary nudge (a 1-pixel window resized when the pointer leaves) is the old workaround for
this. It loses the race on fast or medium moves, and it reads the pointer through XWayland, which
on a Wayland session may not see moves over normal (non-X11) windows. That is why slow moves work
and faster ones leave a copy. The transport does not matter: it happens on USB too.

Plain example: you move the arrow off the tablet's left edge. The last picture the tablet got still
has the arrow 3 px from the edge. GNOME hides the arrow on the cursor plane, nothing else changes,
no new picture is made, and the tablet keeps showing the old one.

### Fix (commit on `fix/tablet-cursor-default`, built, NOT installed)

`host/src/capture/helper.rs`: when the helper starts, the daemon asks GNOME Shell's environment
(`/proc/<pid>/environ` of this user's `gnome-shell`) whether software cursors are forced.

| GNOME Shell | Software cursor setting in the app | What the helper gets |
| :-- | :-- | :-- |
| hardware cursor (now) | off | `USCREEN_CURSOR_EVENTS=1`: the tablet draws the arrow |
| `MUTTER_DEBUG_DISABLE_HW_CURSORS=1` | off | unchanged: arrow in the picture, boundary nudge on |
| not running (another desktop) | off | unchanged |
| any | on (compatibility) | `USCREEN_CURSOR_EVENTS=0`, no nudge (as before) |

An explicit `USCREEN_CURSOR_EVENTS` in the daemon's own environment still wins, so a test run can
still force either mode. The daemon logs which one it chose (`Mouse cursor: drawn by the tablet`).
The tablet app needs no change: `70c4672` already draws `cursor_shape` and `cursor` messages.

Tests: `cargo test` 255 passed, 0 failed, 2 ignored (one new test for reading the flag from an
environment block: set, unset, "0", empty, and a longer name that only starts the same way).

Not yet tested on the tablet. The planned check, with Harsh's yes:

1. Quick proof on the installed build, no install: a drop-in
   `~/.config/systemd/user/uscreen.service.d/20-tablet-cursor.conf` with
   `Environment=USCREEN_CURSOR_EVENTS=1`, `daemon-reload`, restart the service. The helper log must
   say `cursor events on`. Then fast, medium and slow moves off the tablet, on USB and on Wi-Fi.
   Undo: delete that file, `daemon-reload`, restart.
2. Then the fixed build (with records 110 and 111) installed with backups, and the drop-in removed.

### Finding 2: the slow mode switch was the safety guard (MEASURED)

Tray log, 00:20:58 to 00:22:19 IST:

- 00:20:58 the virtual display came back up for Display mode.
- 00:21:01 to 00:21:07 GNOME Shell did not answer the guard's probe three times in a row.
- 00:21:10 the guard removed the virtual display ("the compositor stopped answering") and waited 60 s
  before trying again. Display, Touchpad and Stylus were picked several more times in that minute;
  each only changed the input devices.
- 00:22:10 the guard saw the shell answering in 0.3 s, and the display was back at 00:22:19.

So the wait was the guard doing its job (record 56: a stalled shell with the display up can freeze
the desktop). Open question: why the shell stalled for over 3 s right after the display was created.
The once-a-minute ~0.3 s stall is known; this one was longer. To look into, not fixed here.

### Bugs seen along the way (not fixed yet)

- Every tray mode switch logs `Config written: fps = 60 (was 90), ... wifi_address = "" (was
  "192.0.2.10:35049")`: the old "config writes clobber" bug (record 110). Capture still runs at 90.
- The tablet always reports `transport: "auto"`, also after Harsh chose USB and pressed Apply, and
  `config.toml` still has `preferred_transport = "auto"` for the tablet. The choice is not reaching
  the laptop, or a later write clobbers it. At 00:24:52 the link moved USB to Wi-Fi and back within
  3 s.

### Undo

- Code: `git revert` the commit on `fix/tablet-cursor-default`, or force the old mode with
  `USCREEN_CURSOR_EVENTS=0` in the service's environment.
- Nothing was installed or changed on the laptop or the tablet in this record.

### Install and test (18 Dec, 01:18 to 01:40 IST)

- Backup first: `~/.local/share/uscreen-backups/before-install-0118/` (laptop binaries, host APK,
  `config.toml`, service files, both devices' APKs on `70c4672`, with `SHA256SUMS`).
- Records 110, 111 and 112 installed together as `5646459`: tablet over Wi-Fi with
  `adb -s 192.0.2.10:35049 install -r` (01:20:56, 24.5 s, `firstInstallTime` unchanged, settings
  kept), phone over USB (01:21:28), laptop with `make update` (01:32:46).
- The helper log now says `cursor events on: cursor left out of the stream`, and the daemon
  `Mouse cursor: drawn by the tablet (the compositor uses a hardware cursor, record 112)`.
- encode to display p50 20 to 23 ms, p95 28 to 30 ms; about 5 ms on the wire over USB.
- Harsh, 01:45 IST: "really smooth", no copy of the arrow left behind.
- Frame rate since 01:33: 456 five-second windows, median 83.2 fps, p10 76.6, min 14.6; 6 windows
  under 30 fps, each next to a GNOME Shell probe spike (204 to 432 ms). The shell stall is separate.

### Updating over Wi-Fi (no cable, no full reinstall)

The daemon already does this: on every connect, USB or Wi-Fi, it compares the tablet's app version with
its own APK (`installer::check_on_connect`) and, when they differ, runs `adb install -r` through the same
link, shows "Updating App" on the tablet and reopens the app. `install -r` keeps the app's data and
settings. Record 113 used this path: the tablet updated itself in 26 s.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/112_cursor_copy_left_on_the_tablet.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/112_cursor_copy_left_on_the_tablet.md)
