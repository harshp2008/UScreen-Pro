---
title: "124 Memory watchdog, a first look at GNOME's own virtual screen, and Locate Pointer on the..."
sidebar:
  order: 84
  label: "124 Memory watchdog, a first look at GNOME's own virtual scr"
---

Date: 18 December 2026, 19:20 to 19:50 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, 23.4 GB RAM, GNOME 46.2 Wayland, Ubuntu 24.04), laptop panel eDP-1 1920x1080 at 60 Hz, scale
1; tablet SM-X616B (2560x1600, 90 Hz) as UScreen screen DVI-I-1 at 1472x920, scale 1, with the
tablet's sharpening pass (record 119). gnome-shell was the same process (PID 6613) before and
after every step below.

| Field | Value |
| :-- | :-- |
| **ID** | 124 |
| **Date** | not recorded |
| **Build** | `686a829`, `54471bd`, `97288a2-dirty`, `1c4d415` (as written in the file) |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/124_tools/`; not published. |

## What was tested

**Number note:** this record was first written as record 123. The virtual-screen research work
(branch `research/virtual-screen-backends`) also wrote a record 123 (virtual-screen library
research), so this one was renumbered to 124 the same evening. Commits `686a829` and `54471bd`
still say "Record 123" in their titles; they mean this record. The backup file name
`loadtest.sh.before-r123` is kept as it was.

### What the owner asked (18 Dec 2026)

- 19:21 IST: "It says host version is out of sync with the device, so the app needs to be updated.
  So can you check and install it? And while you're doing that, just do everything else as well.
  Do the watchdog, do the screen test, do everything. See the backlog and implement the next idea
  or the next thing that we want to implement. Whatever is small and reasonable... But before that,
  make sure you complete just the testing and installing and other stuff, just to get the second
  screen working up properly."
- 19:25 IST: add a "find my mouse" feature like Windows PowerToys to the backlog.


## Result

### The version warning (fixed first)

- **Cause:** the tablet app was a test build from record 119 (`97288a2-dirty`) and the laptop
  host was `8169905`. The app compares the host's version string with its own
  (`ConnectionScreen.kt`, "Host version mismatch") and warns when they differ.
- **Fix:** built and installed everything from one clean commit, `1c4d415` (records 120 to 122,
  which includes the tablet sharpening), with `./build-all.sh`. The daemon then put the matching
  app on the tablet by itself.
- **Checked at 19:28:** host, tablet app and desktop app all `1c4d415`; tablet log
  `UScreenSharpen: sgsr 1472x920: 89.0 fps`; end-to-end 24 ms (p95 31 ms); no "mismatch" text on
  the tablet screen (UI dump). Backup of the build before it:
  `~/.local/share/uscreen-backups/before-install-1923-r122/`.
- After the watchdog install below (19:41), the same check: host and tablet `686a829` (the
  daemon logged `updated 1c4d415 -> 686a829`), 86.7 to 90.0 fps, end-to-end 22.8 ms (p95 26.7 ms),
  no warning.

### Memory watchdog (record 120's pick A, first half)

Branch `feat/pressure-watchdog` (from `1c4d415`), commit `686a829`.

**What it does.** A new task in the daemon (`host/src/daemon/pressure.rs`) reads, every 2 s:
- `/proc/pressure/memory` (`some avg10`, `full avg10`), the share of time something waited on memory;
- `/proc/pressure/cpu` (`some avg10`);
- `MemAvailable` from `/proc/meminfo`.

| Condition | Held for | Then |
|---|---|---|
| memory `some` ≥ 10 % or available < 1536 MB | 10 s | one desktop notification (critical), log line `Memory is nearly full` |
| it calms down | 10 s | log line only; a later warning still waits for the cooldown |
| a second warning | within 10 min of the last | held back |
| CPU `some` ≥ 40 % | 10 s | log line only (`CPU is starved`) |

The notification is titled "Memory is nearly full" and says how much is left and which three apps
use the most, for example "chrome 6.7 GB, gortex 1.6 GB, claude-desktop 1.1 GB".

**Choices made, so they can be undone:**
- **It only warns.** It never closes, kills or slows anything. Ubuntu's systemd-oomd still does
  its own job at 50 % pressure (record 120).
- **It does not lower the frame rate yet.** Record 120 suggested "warn and lower fps". Today a
  frame-rate change restarts the capture helper and re-creates the tablet screen (a monitor
  hotplug, `supervisor.rs` `needs_helper_restart`), which would make the windows on it jump.
  Lowering fps without a hotplug needs a pacing change in the helper. That is a design call for
  the owner, so it is left out.
- **Memory per app uses PSS, summed by process name.** The first version used VmRSS and reported
  "chrome 13.7 GB" because Chrome's processes share memory and RSS counts it once per process.
  PSS splits shared pages between them, which gave "chrome 6.7 GB" on the same machine.
  `/proc/<pid>/smaps_rollup` is read; VmRSS is the fallback when that file can't be read.
- **On by default,** with `memory_watchdog = false` in `config.toml` to turn it off. The desktop
  app's config type keeps keys it doesn't know (`#[serde(flatten)] extra`), so saving from the
  app doesn't drop the setting.
- **Thresholds are constants for now**, with an environment override
  `USCREEN_PRESSURE_TEST_AVAIL_MB` (and a 60 s cooldown when it's set) for testing only.

**Tests.**
- `cargo test -p uscreen`: 264 passed, 0 failed, 3 ignored (40.9 s). Seven tests are the
  watchdog's (six run by default, one live test ignored by default): parsing pressure, meminfo, status and PSS lines; one warning after the hold time
  and a calm message after; a short spike says nothing; the cooldown holds a second warning back;
  CPU is tracked on its own; the GB formatting.
- The ignored live test (`--include-ignored`) read this laptop for real: memory `some` 0.14 %,
  6.1 GB available, top three "chrome 6.7 GB, gortex 1.6 GB, claude-desktop 1.1 GB", and sent one
  test notification ("UScreen test: memory warning") to the desktop.
- `cargo clippy`: one warning in the new file (`map_or(true, ..)`), fixed to `is_none_or`.
- After install, the daemon logged at 19:41:16:
  `Pressure watchdog on: warns when memory pressure >= 10% or available < 1536 MB for 10 s`.
- **Not tested:** a real low-memory event through the running service. That needs a restart of
  the service with the test variable set, which re-creates the tablet screen twice; the alert
  path is covered by the unit tests and the live notification test.

**Limitations.** One notification channel (`notify-send`); nothing on the tablet. Only the top
three names, so a game inside Chrome shows as "chrome".

### GNOME's own virtual screen: first probe (record 122, step 1)

Record 122 plans to use each desktop's own virtual screen where one exists, with EVDI as the
fallback. On GNOME that is Mutter's screen-cast `RecordVirtual`. This probe asks Mutter for a
virtual monitor and receives its frames, with nothing in UScreen changed.

**How** (`124_tools/virtual_probe.py`):
1. A Mutter remote-desktop session plus a linked screen-cast session, so the pointer can be moved
   inside the virtual monitor by absolute position (`NotifyPointerMotionAbsolute`), which is also
   how a native UScreen backend would send the tablet's touches.
2. `RecordVirtual` with the cursor drawn into the frames; frames come over PipeWire into
   GStreamer (`pipewiresrc`), asking for 1472x920 at up to 60 fps.
3. Three 10 s phases: idle, pointer circling inside the virtual monitor (120 moves a second from
   a script), idle again. For each: frame count, fps, longest gap, gnome-shell CPU.

Mutter made the monitor straight away: `Meta-0`, "Virtual remote monitor", offering
`user@example.com` (the only rate offered, because this probe asked for at most 60 fps; **correction, record 125:** GNOME 46 makes the screen at whatever rate the app asks for, and it made 90 Hz and 120 Hz screens there). It went away when the session stopped. gnome-shell
stayed PID 6613 through both runs.

| Run (19:43 to 19:45) | Phase | Frames | fps | Longest gap | Gaps over 50 ms | gnome-shell CPU |
|---|---|---|---|---|---|---|
| Shared-memory frames | idle | 92 | 9.2 | 253.8 ms | 56 | 35.9 % |
| | pointer | 467 | 46.7 | 83.0 ms | 2 | 40.1 % |
| | idle again | 121 | 12.1 | 238.6 ms | 47 | 28.0 % |
| DMA-BUF frames (GPU memory) | idle | 84 | 8.4 | 221.8 ms | 55 | 32.3 % |
| | pointer | 402 | 40.2 | 75.2 ms | 1 | 36.9 % |
| | idle again | 82 | 8.2 | 221.7 ms | 54 | 30.0 % |

For comparison, the same kind of test on today's EVDI tablet screen (`124_tools/evdi_circle.py`,
19:42, UScreen running as usual): gnome-shell 23.3 % CPU idle, 27.1 % with the pointer circling on
the tablet; the tablet showed 89.5 to 90.0 fps throughout. EVDI was running during the virtual
probe too, so the virtual monitor's own cost is roughly the difference: about 5 to 13 points of
one core.

**What this shows:**
- **It works on this GNOME 46.2 without a log out or a kernel module,** and the pointer can be
  driven inside it.
- ~~**60 Hz is the ceiling,** against 90 Hz with EVDI today (record 122's first decision).~~ **Wrong, see record 125:** the 60 came from this probe's own request. Asking for 90 gave a 90 Hz screen and about 60 to 73 frames a second.
- **Frames come only when something changes.** Idle gave 8 to 12 frames a second, not 60; the
  cause of those idle frames isn't known yet (nothing was visibly moving).
- **With the pointer moving it gave 40 to 47 fps, not 60.** This probe moves the pointer with one
  blocking D-Bus call per move, so the probe itself may be the limit. The next probe should play
  a moving picture on the virtual monitor (as record 115's load test does on EVDI) and measure
  time from the change to the frame.
- **DMA-BUF frames cost GNOME about 3 to 4 points less CPU** than shared-memory copies.

### Locate Pointer on the tablet, and the find-my-mouse idea

GNOME already has Locate Pointer (Settings > Accessibility; tap Ctrl and rings appear around the
pointer). It was off on this laptop (`locate-pointer false`).

**Test** (`124_tools/locate_pointer_test.sh`, 19:36): turned it on for the test only, recorded the
tablet screen with `screenrecord`, moved the pointer to the tablet, tapped Left Ctrl once from a
temporary virtual keyboard, then set it back to `false` (checked). Frames were compared at 10 a
second inside a 500x500 window around the pointer (at about 1910, 950 on the tablet).

- Before the tap: no change at all in that window for 1.2 s.
- After the tap: a ring centred on the pointer, its middle growing from about 34 to 45 tablet
  pixels out and its edge reaching 66, then fading, all in about 0.9 s.

So **GNOME's ring does show on the tablet**, but it is small (66 tablet pixels is about 38 of the
tablet's logical pixels) and quick. The find-my-mouse idea (dim every screen except a large circle
around the pointer, until the mouse moves) is in `docs/backlog.md` under Pen and input. Nothing
was changed to his settings.

### Small backlog item: the load-test script's `set -u` bug

Record 115's `loadtest.sh` (`~/.local/share/uscreen-research/115/`, copy in `124_tools/`) stopped
with "unbound variable" when GNOME Shell or the helper wasn't running, because an empty process
id reached `/proc/$1/stat` under `set -u`. Now the CPU reads 0, a warning is printed, and the row's
label is marked (`[no-shell]`, `[no-helper]`, or `[INVALID-shell-restarted]` when gnome-shell's
id changed during the run). Checked with `124_tools/test_loadtest_fix.sh`: syntax ok, empty id
gives 0, the old line reproduces "unbound variable". Backup of the old script:
`~/.local/share/uscreen-backups/loadtest.sh.before-r123`.

Left for later, not small: the helper makes one extra copy per frame because 920 is not a multiple
of 16 (`size not a multiple of 64x16` in the log). The fix is either a 1472x912 or 1472x928 mode
(changes the picture's shape) or encoding a padded 928-line frame and cropping it in the stream
header, which needs its own test on the tablet.

### Rollback

- Watchdog build: copy `uscreen`, `evdi_helper`, `uscreen-menu`, `uscreen-pro-gui` from
  `~/.local/share/uscreen-backups/before-install-1938-r123/` to `~/.local/bin/`, copy
  `app-debug.apk.host` to `~/.local/share/uscreen/app-debug.apk`, run
  `systemctl --user restart uscreen`; the tablet reinstalls the app by itself. Or keep the build
  and set `memory_watchdog = false`.
- Load-test script: copy the backup above over `loadtest.sh`.
- The Locate Pointer and virtual-monitor tests changed nothing that stays.


## Not verified

- Idle frames from the virtual monitor (8 to 12 a second) are unexplained.
- The virtual probe's pointer rate may be limited by the probe, not by GNOME.
- A real low-memory alert through the running service wasn't triggered.

## Sources

- [`experiments_and_findings/124_memory_watchdog_virtual_screen_probe_and_locate_pointer.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/124_memory_watchdog_virtual_screen_probe_and_locate_pointer.md)
