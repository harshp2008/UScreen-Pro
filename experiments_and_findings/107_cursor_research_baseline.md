# 107: Cursor research, baseline run (in progress)

Date: 2026-12-17 (IST). Machine: Main laptop, Ubuntu 24.04, GNOME Shell 46.0 / mutter 46.2,
Wayland, fractional scaling on. Tablet: Samsung SM-X616B (R52X708AEHK), USB 2.0, Android API 36.
`/etc/environment` still sets `MUTTER_DEBUG_DISABLE_HW_CURSORS=1` (software cursor, see RCA 56).
Branch: `exp/cursor-research` in a separate worktree at `f99fb67`. The owner's main checkout and
its uncommitted changes were not touched.

Goal: measure the current setup (software cursor on) before any cursor change, so a later change
can be compared with exact numbers. The owner asked that nothing in UScreen change without this
research and testing, because earlier cursor fixes made the move from one screen to the other slow.

## Done

1. Built the host from the clean tree `f99fb67` (`cargo build --release`, 2 min 34 s) and the
   helper with gcc, both inside the worktree. Nothing copied to `~/.local/bin`.
2. 01:50:39 IST: started the test daemon from the worktree
   (`./target/release/uscreen --helper host/evdi/evdi_helper start`, PID 127975).

## Bug found: a clean test build disturbs the tablet app

What happened (MEASURED, daemon log `/tmp/uscreen-baseline-daemon.log`):

- The tablet app reports `f99fb67-dirty` (built from the owner's tree with uncommitted changes). The
  clean test host reports `f99fb67`. The host saw the mismatch and on its own ran
  `adb install -r ~/.local/share/uscreen/app-debug.apk` (the owner's own APK, dated 2026-11-24).
- After that install the tablet still reported `f99fb67-dirty`, so it is the same build the tablet
  already had. The host logged: "installed, but the device reports version 'f99fb67-dirty' while
  the host is 'f99fb67'".
- The test host never showed a picture: "Codec config not available after 5s" on every client
  connect, "EVDI output did not appear in kscreen-doctor within 3s", then the guard removed the
  virtual display ("the compositor stopped answering") and waited 60 s. The tablet showed
  "waiting for UScreen desktop" and the version mismatch. GNOME Shell kept running (same pid 6197).

Fix applied at 01:52 IST:

- Stopped the test daemon (SIGTERM to PID 127975; its helper exited with it).
- Started the owner's own installed build as a transient user unit:
  `systemd-run --user --unit=uscreen-restore --collect ~/.local/bin/uscreen --helper ~/.local/bin/evdi_helper start`.
  Its log: "APK check R52X708AEHK: device f99fb67-dirty matches host f99fb67-dirty", virtual
  display created, streaming. Stop it with `systemctl --user stop uscreen-restore`.

Why the normal service does not start: `uscreen.service` has a drop-in whose `ExecStart` points at
`~/Documents/GITHUB PROJECTS/UScreen/target/release/uscreen`, and `target/release` is empty, so the
unit fails with 203/EXEC. Not changed.

Lesson for the rest of this research: test with a build whose version string matches the tablet
app (the owner's own tree or binary), or the version check reinstalls the app and the test is not
a fair baseline. Why the clean build got no picture is not known (GUESS: the codec config and the
display probe differ between the two trees; not checked).

## First baseline numbers (owner's build, software cursor on)

From the restored daemon's own latency lines, 01:53:14 and 01:53:19 IST, idle desktop, no mouse test:

| Measure | p50 | p95 |
| :-- | :-: | :-: |
| encode to display | 28.6 / 29.5 ms | 35.7 / 35.4 ms |
| tablet decode + render | 20.3 / 21.1 ms | 26.1 / 26.3 ms |
| TRUE end to end | 72.6 / 75.1 ms | 90.8 / 88.8 ms |
| request to ready (helper) | 14.9 / 15.4 ms | 204.8 / 198.3 ms |

Helper: about 21.8 grabs per second at that moment; ffmpeg 41 fps at that sample. Power profile was
`power-saver`, so Max Performance Mode was not applied.

## Owner's hands-on check (01:54 IST)

With his own build running and the software cursor on, the owner used the tablet: mouse movement
fine, no artifacts or cursor trails seen at that moment. He notes the trails may come back later
(earlier they built up over a long session). Not timed or recorded on video.

## To do

- `uscreen doctor --latency` sweep across both screens with the owner's build. It moves his mouse
  for 10 s, so it runs only when he says so.
- Watch for the trails coming back over a long session, and note the time and uptime when they do.
- Boundary-crossing test: how long the cursor takes to cross, and whether it stutters.
- Then plan the hardware-cursor test (needs a log-out, the owner's step) and the prototypes.

## Bugs

- B1: a host whose version differs from the tablet app reinstalls the app on its own during a
  normal start. Above.
- B2: `uscreen.service` points at an empty `target/release` (203/EXEC). Above.
