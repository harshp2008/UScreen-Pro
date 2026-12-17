---
title: "108 Porting upstream UScreen fixes up to 1.2.20, and making the app point at UScreen Pro"
sidebar:
  order: 69
  label: "108 Porting upstream UScreen fixes up to 1.2.20, and making "
---

**Date**: 2026-12-17
**Branch**: `feat/upstream-sync-1.2.20`, branched from aa6b0c9 (the working-version branch of 24 Nov, named in Sources)
**Upstream compared**: majmichu1/UScreen main, releases 1.2.13 to 1.2.20
**Build**: aa6b0c9-dirty (uncommitted until this record was written)
**Verdict**: Five upstream fixes were ported and every update check and link now points at UScreen Pro, with all 224 tests passing; it still has to be installed and measured on the tablet.
**Status**: merged with the tablet-drawn cursor work and running on the tablet as a test build since 13:20 IST; latency unchanged, adb restart now recovers by itself.

| Field | Value |
| :-- | :-- |
| **ID** | 108 |
| **Date** | 2026-12-17 (as written in the file) |
| **Build** | `aa6b0c9-dirty`, `239c563` (as written in the file) |
| **Verdict** | Five upstream fixes were ported and every update check and link now points at UScreen Pro, with all 224 tests passing; it still has to be installed and measured on the tablet. |
| **Raw results** | not recorded |

## What was tested

UScreen Pro forked from upstream at 1.2.12. Upstream has since shipped eight releases. This record says which of their fixes were brought over, which were left out and why, and what was changed so the app's update check, links and package metadata point at harshp2008/UScreen-Pro instead of the original repo. Upstream is one large `main.rs`, so nothing was cherry-picked: every fix was rewritten against UScreen Pro's module layout.

### What was tested

- `cargo test -p uscreen` before the change: 218 passed, 2 ignored, 0 failed.
- `cargo test -p uscreen` after the change: 224 passed, 2 ignored, 0 failed (6 new tests).
- `cargo clippy -p uscreen`: no warnings (only the usual "building with uncommitted changes" note).
- `cargo fmt -p uscreen --check`: clean.
- Android: `./gradlew --offline compileDebugKotlin` with JDK 21 (Gradle 8.11 can't run on the default JDK 25): build OK.
- The GUI (`uscreen-pro-gui/`) was not changed.
- `bash -n scripts/publish-release.sh`: OK. `extensions/uscreen-app-lock/metadata.json` parses as JSON.
- Mutation check on the new relaunch backoff: with the old logic put back, the crash-loop test fails with "relaunched 97 times in 20 minutes", and one other test fails too. The file was restored afterwards.


## Result

### What changed



### The tablet app is no longer relaunched in a tight loop when it keeps crashing

In plain words: the daemon has a watchdog that reopens the UScreen app on the tablet if it closes. It waits 5 s, then 10 s, 20 s and so on, up to 10 minutes, so a broken app isn't hammered. The bug was that the watchdog reset the wait back to 5 s every time it saw the app running, even if the app had only been up for a second before crashing again.

Example: the app crashes 2 s after it opens (say, a bad decoder on the tablet). Before: open, crash, the watchdog sees it alive for a moment, resets to 5 s, reopens, crashes, and so on. In a 20-minute simulation that was 97 relaunches. After: the wait only resets once the app has stayed up for longer than the current wait. The same simulation now gives fewer than 15 relaunches, and the wait climbs to at least 320 s.

Code: new `host/src/daemon/session/backoff.rs` (`RELAUNCH_WAIT_START`, `RELAUNCH_WAIT_MAX`, `wait_after_seen_running`, `next_wait`, four tests). `monitor.rs` and `extra.rs` use it for slot 0 and every extra tablet.

Undo: in `monitor.rs`, set the wait back to `RELAUNCH_WAIT_START` in the `Some(true)` arms instead of calling `wait_after_seen_running`.

### The stream comes back after the adb tunnels are lost

In plain words: the video and input go over two `adb reverse` tunnels. If anything runs `adb kill-server` (Android Studio does this, so does unplugging and replugging in some cases), the tunnels disappear but the daemon thinks the tablet is still connected. The tablet then sits on a frozen or black screen until you restart the daemon.

Example: you open Android Studio while UScreen is running. Before: the tablet freezes and stays frozen. After: within one monitor tick the daemon sees the tunnels are missing from `adb reverse --list` and sets them up again.

Code: `host/src/net/adb/forwarding.rs` gains `restore_forwarding` and `reverse_present` (with a test). The monitor loop calls it for slot 0 and each extra tablet that is connected, real (not the fake test device) and not paused.

Cost: one `adb reverse --list` per tablet per tick, with a 2 s timeout. If adb itself is hung, the tick can wait up to 2 s per tablet. That is the same as upstream and the same as the other adb calls already in the loop.

Undo: delete the "port-forwarding watchdog" block in `monitor.rs`.

### `uscreen doctor` stops telling an Intel or AMD laptop to use hevc_nvenc

In plain words: the tablet check in `uscreen doctor` always suggested `hevc_nvenc`, an NVIDIA encoder, even on a laptop with an Intel GPU, where that encoder doesn't exist. It also suggested ticking 10-bit without checking that 10-bit works.

Example: on this laptop (Intel, `h264_vaapi` in the config) doctor used to print a hint for `hevc_nvenc`. Now it tries `hevc_vaapi`, prints the hint only if that encoder actually works, and mentions 10-bit only if a 10-bit test encode passes.

In UScreen Pro only `hevc_nvenc` streams 10-bit (Main10). `hevc_vaapi` deliberately stays 8-bit, because converting NV12 to P010 on the CPU cost about 240 % CPU. So the new 10-bit probe says "hevc_vaapi encodes 8-bit only in UScreen Pro" instead of running a test the stream would never use.

Code: `host/src/capture/encoders.rs` (`uses_ten_bit`, `probe_ten_bit`, a `ten_bit` argument on `setup_args` and `probe_with`, a new test), `host/src/cli/doctor/tablet.rs`, and `uscreen check-encoder --ten-bit` in `cli/mod.rs`, `cli/commands.rs`, `main.rs`. `capture/spawn.rs` now uses `uses_ten_bit`; the ffmpeg command it builds is unchanged.

Not ported on purpose: upstream also probes 10-bit when a stream starts. That would add work to the capture path for no gain here, so the capture path is left as it was.

Undo: revert `tablet.rs` to always use `hevc_nvenc`; the `--ten-bit` flag is optional and harmless to keep.

### Stopping the service no longer kills a daemon that a restart just started

In plain words: the service files had `ExecStop=/usr/bin/uscreen stop`. Systemd already sends SIGTERM to the daemon on stop, and the daemon then winds down its helper and ffmpeg. The extra `uscreen stop` could run after the old daemon had already gone, and then stop whatever daemon had been started in the meantime.

Example: you click "restart daemon" in the settings window. Before: sometimes the new daemon came up and was stopped a moment later by the old unit's `uscreen stop`. After: nothing sends that second stop. This is the same fix as upstream 1.2.18.

Upstream also switched to `KillMode=mixed`. That was not adopted, so the helper's shutdown stays exactly as it was: with the default `KillMode=control-group` everything the daemon started in its group is stopped with it, and the tray code relies on that (the settings app is started outside the group on purpose).

Code: `packaging/uscreen.service` and `scripts/uscreen.service` (ExecStop removed, comment added). This only takes effect when the unit file is reinstalled.

Undo: put the `ExecStop=` line back.

### Update check, links and packaging point at UScreen Pro

- `host/src/daemon/update.rs`: the update check now reads harshp2008/UScreen-Pro's GitHub releases. That repo has no releases yet, so the API answers 404 and the check stays silent (no "new version" notice) until a first release is published. Before, it compared against upstream and could tell you about an upstream release you can't install over UScreen Pro.
- Tablet app, `ConnectionScreen.kt`: the banner stays, it now reads "UScreen Pro is working." and the GitHub link opens harshp2008/UScreen-Pro.
- `extensions/uscreen-app-lock/metadata.json`: url now his repo.
- `packaging/arch/PKGBUILD`, `packaging/rpm/uscreen.spec`, `packaging/deb/control`: homepage/url/source now his repo.
- `scripts/uscreen.service`: Documentation= now his repo.
- `scripts/publish-release.sh`: publishes to harshp2008/UScreen-Pro, release title "UScreen Pro <version>". While editing it I first wrote `$REPO` inside a quoted heredoc, where the shell does not expand it; fixed by passing the repo to the Python part as an argument.
- `CITATION.cff`: title UScreen Pro, version 1.3.0, his repo and site, with majmichu1 kept as an author of the original.
- `CHANGELOG.md`: links to his releases, plus upstream's for versions up to 1.2.12; new Unreleased section for this work.
- Website `shortcomings.md` and `update.md`, and `docs/installation.md`: say the update notice uses UScreen Pro's releases and waits for a first release.

Kept on purpose: the LICENSE, the README and website credit to the original project, links to upstream issues in the CHANGELOG, and `docs/codebase-changes.md`, which is a history.

### Merge check with the cursor work (17 Dec, 11:57)

The tablet-drawn cursor work runs on its own branches at the same time, so I checked that the two will not fight before anything is installed. Nothing was changed on the cursor branches; the check ran in a throwaway worktree that was removed afterwards.

- `feat/tablet-drawn-cursor` (239c563, same base aa6b0c9): merges with this branch with no conflicts. The only file both touch is `ConnectionScreen.kt`: this branch changes the banner text and link, the cursor branch wraps the video surface in a frame with the cursor overlay, and git combined both. Merged tree: `cargo test` 231 passed, 2 ignored, 0 failed; Android `compileDebugKotlin` and `testDebugUnitTest` OK. Clippy has one warning, `manual_div_ceil` in `host/src/net/cursor.rs:150`, which comes from the cursor branch.
- `exp/cursor-research` (daf5d73, record 107): the only conflict is the generated `website/src/content/docs/experiments/index.md`. Fix: take either side and run `node website/scripts/convert-experiments.mjs` again, which rebuilds the index from all records.

Plan once the tablet is free: merge `feat/tablet-drawn-cursor` into this branch, back up the installed daemon and tablet app, install the merged build, run the record 107 sweep, and roll back to the backup if laptop-to-tablet lag or cursor rate is worse than the baseline.

### On the tablet: combined build against the cursor test build (17 Dec, 13:15 to 13:23 IST)

Harsh said to go ahead without asking (17 Dec, 11:55 IST). This branch now also holds the tablet-drawn cursor work (`feat/tablet-drawn-cursor` up to 7f3f2ee, merged in e08fd2f) and record 107 (`exp/cursor-research` up to fb1b78a, merged in 1702921). The website pages were regenerated after both merges.

How it was run, the same way record 107 ran its test builds:
- Before: the cursor test build `239c563-tc6` (unit `uscreen-tabletcursor6`, files in `~/.local/share/uscreen-research/107/build-tc6`). The tablet had its app, `239c563-tc6`, sha256 6b7dc00c, which matched the copy kept in that folder, so that folder is the rollback.
- After: build `1702921-us1` in `~/.local/share/uscreen-research/108/build-us1` (`uscreen` bae3081e, `evdi_helper` 34d43168, `dist/app-debug.apk` 843cc436), started as the transient unit `uscreen-sync108` with `USCREEN_CURSOR_EVENTS=1`. The daemon saw the version difference and put the new app on the tablet itself (`adb install -r`, settings kept).
- Harsh's own files (`~/.local/bin/uscreen`, `evdi_helper`, `~/.local/share/uscreen/app-debug.apk`) and his `uscreen.service` were not touched.
- Latency: `uscreen doctor --latency --secs 10` (continuous) and `--sparse`, which move a synthetic mouse across both screens. Raw output: `~/.local/share/uscreen-research/108/before-tc6.txt` and `after-us1.txt`.

| Run | Build | frames acked | encoder to tablet screen p50 / p95 | capture-ready to screen p50 / p95 | host stages p50 / p95 |
| --- | --- | --- | --- | --- | --- |
| continuous | tc6 (before) | 388 | 30.6 / 46.9 ms | 78.8 / 96.1 ms | 49.7 / 68.6 ms |
| sparse | tc6 (before) | 372 | 30.7 / 57.8 ms | 77.6 / 93.8 ms | 48.1 / 68.3 ms |
| continuous 1 | us1 (after) | 379 | 29.9 / 44.3 ms | 78.1 / 97.0 ms | 48.2 / 70.3 ms |
| continuous 2 | us1 (after) | 384 | 28.4 / 43.6 ms | 76.8 / 93.1 ms | 47.8 / 68.4 ms |
| sparse 1 | us1 (after) | 377 | 30.0 / 56.4 ms | 79.9 / 95.7 ms | 48.1 / 70.8 ms |
| sparse 2 | us1 (after) | 379 | 30.6 / 57.1 ms | 80.4 / 99.2 ms | 50.6 / 69.2 ms |
| sparse 3 | us1 (after) | 378 | 29.7 / 54.4 ms | 79.1 / 97.2 ms | 50.5 / 68.9 ms |
| sparse 4 | us1 (after) | 378 | 31.0 / 56.8 ms | 79.4 / 95.4 ms | 47.9 / 65.2 ms |

- MEASURED: continuous motion is the same or slightly better (76.8 to 78.1 ms against 78.8 ms).
- MEASURED: sparse motion reads 1.5 to 2.8 ms higher at p50 (79.1 to 80.4 against one 77.6 ms run). Its two parts, host stages and encoder to screen, are the same in both builds, and the end-to-end figure is taken from only 98 to 109 frames per run, so this is read as run-to-run noise, not a slowdown. Record 107's own baseline runs spread over 72.6 to 77.6 ms.
- MEASURED: frame rate 38 to 41 fps in both (ffmpeg's own counter), the same as record 107's round 2.
- So the combined build stays installed. Rollback: `systemctl --user stop uscreen-sync108`, then start the tc6 build again with `systemd-run --user --unit=uscreen-tabletcursor6 --collect --setenv=USCREEN_CURSOR_EVENTS=1 ~/.local/share/uscreen-research/107/build-tc6/uscreen --helper ~/.local/share/uscreen-research/107/build-tc6/evdi_helper start`; it puts its own app back on the tablet.

### Live test of the port-forwarding fix

- Before, by accident: at 13:11:24 IST the gateway restart took the adb server down. The tc6 build (which does not have the fix) lost both reverse tunnels (`adb reverse --list` empty), the tablet said "connection refused", and it stayed that way for about 8 minutes, until the unit was restarted by hand at 13:19.
- After, on purpose: `adb kill-server` at 13:22:55 with the combined build running. At 13:22:58.7 the daemon logged "Port forwarding on DEVICE_SERIAL was gone (adb server restarted?) — set up again", the tablet reconnected at 13:22:59.6 and frames were acknowledged again in the next 5 s window. About 4 seconds, with nobody touching anything.
- Seen along the way: stopping the tc6 unit also ended the adb server, because the daemon had started it inside its own group of processes; the new daemon started a fresh one. Harmless, noted for later.

### Upstream changes left out, and why

- **EVDI picks the lowest free card**: lives in the C helper next to the cursor code that the tablet-cursor work is changing, and UScreen Pro's daemon already pins the card it uses. Left for after the cursor work lands.
- **Automatic tablet slots (upstream #73)**: UScreen Pro already has its own multi-tablet slots; merging two designs is a design decision, not a fix.
- **Avoid the display cutout**: changes how touches map to the screen, which would need re-testing all the pen work in records 81 to 103.
- **X11 lazy pen mapping**: this setup is GNOME Wayland only.
- **KillMode=mixed**: see change 4.

### Follow-ups to decide

- The package Maintainer fields (PKGBUILD, spec, deb control) still name upstream's maintainer. Changing them means putting a name and contact on the packages, which is your call.
- The old upstream GitHub Pages files under `docs/` are still in the repo; the Starlight site in `website/` is what is published.
- The update notice will only work once a release is published on harshp2008/UScreen-Pro.

### Sources

- Upstream clone compared: majmichu1/UScreen main (tags v1.2.13 to v1.2.20).
- Code: `host/src/daemon/session/backoff.rs`, `host/src/daemon/session/monitor.rs`, `host/src/daemon/session/extra.rs`, `host/src/net/adb/forwarding.rs`, `host/src/capture/encoders.rs`, `host/src/capture/spawn.rs`, `host/src/cli/doctor/tablet.rs`, `host/src/daemon/update.rs`, `packaging/`, `scripts/`, `android/app/src/main/java/com/uscreen/ui/ConnectionScreen.kt`.
- Base branch: `wip/dynamic-pen-gnome-only-2026-11-24`.
- Baseline latency: record 107 (on branch exp/cursor-research).


## Not verified

- The latency sweep was re-run (above), but the cursor feel on the tablet with the combined build is Harsh's to judge.
- The service change was not tried with a real `systemctl restart`.
- The daemon's startup log still prints "10-bit: true" when the setting is on but ignored for an 8-bit encoder. Cosmetic.

## Sources

- [`experiments_and_findings/108_upstream_sync_1.2.20.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/108_upstream_sync_1.2.20.md)
