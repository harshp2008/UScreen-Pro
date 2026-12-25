---
title: "131 Settings that would not stay, and settings pages that offered what could not work"
sidebar:
  order: 91
  label: "131 Settings that would not stay, and settings pages that of"
---

**Date**: 2026-12-25, 06:34 to 07:30 IST
**Branch**: `fix/settings-persistence` (from `main` at 47014e9)
**Build**: commits 1d942b9 to 646eac9
**Verdict**: PASS by test, on the laptop only. Nothing was installed, and nothing has run against the tablet yet.

| Field | Value |
| :-- | :-- |
| **ID** | 131 |
| **Date** | 2026-12-25 (as written in the file) |
| **Build** | `1d942b9`, `646eac9` (as written in the file) |
| **Verdict** | PASS by test, on the laptop only. |
| **Raw results** | Kept in the repository under `experiments_and_findings/131_evidence/`; not published. |

## What was tested

Unattended work-queue run `uscreen-config-bugs`, attempt 1. The tablet was not used: this is config code.

### Machine and tools

| | |
| :-- | :-- |
| Laptop | main laptop, hostname `user` |
| CPU | Intel Core Ultra 7 155H, 16 cores, 22 threads |
| RAM / swap | 22 GiB / 8 GiB (swap full while running) |
| GPU | Intel Arc Graphics (Meteor Lake-P) |
| OS | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.98.1, cargo 1.98.1, node 24.24.0, npm 11.21.3, Google Chrome (headless), playwright-core 1.x |
| Load | load average 2.3 / 4.6 / 6.1 at the start, 4.8 / 5.2 / 5.2 at the end; several other Claude runs |

No timing or frame-rate measurement was taken, so `QUIET` was not used.

### What was tested

Record 112 reported that every tray mode switch logged `Config written: fps = 60 (was 90), ...,
wifi_address = "" (was ...)`, and that a preferred transport of USB went back to `auto`. Every
place that writes `config.toml` was traced. The laptop's own journal and config file were read
(not changed): the config held six device profiles, five of them keyed by an `ip:port` address.
Then the settings-page items of the same list were taken one by one.

Rust tests ran with `HOME` and `TMPDIR` inside the worktree's ignored `target/` directory, so none
could reach the real config. The pages were checked in headless Chrome against the app's browser
mock (`131_evidence/ui_settings_check.mjs`), before and after. Window raising was checked in a
private headless GNOME Shell (`131_evidence/raise_window.sh`); the real display layout was read
before and after and was unchanged.


## Result

### Result: settings that were rewritten or lost

| # | Fault | Fix (commit) |
| :-- | :-- | :-- |
| 1 | The "Config written" log compared bare key names across the whole file. `fps` or `wifi_address` in two sections read as a change, so an unchanged file "rewrote" settings | compare by section (1d942b9) |
| 2 | The daemon dropped keys it does not know on every save, including the desktop app's `tailscale_host_ip` and `tailscale_target_ip` | keep them (3b37105) |
| 3 | Device setup and Wi-Fi provisioning saved a copy of the config loaded before `adb` calls that take seconds, reverting changes made meanwhile. The desktop app's Forget did the same | one locked load-change-write step, shared with the desktop app (5624741) |
| 4 | A config with a typo loaded as defaults, and the next save wrote those defaults over it | never write over a file that does not parse (5624741) |
| 5 | The desktop app wrote the file in place, so the daemon could read half of it | write beside it and rename (5624741) |
| 6 | A background saver wrote every live stream setting into the global config whenever any changed, including values just read from a device's profile (a frame rate capped at the tablet's panel, its resolution) | save only what a device sends (9ad57dc) |
| 7 | Over Wi-Fi the profile was looked up by the `ip:port` adb name: a new junk profile each time, and the device's own settings, app lock and tray mode ignored | look up by hardware serial first (9ad57dc) |
| 8 | Each time it connected, the tablet sent its transport setting (default `auto`) and the daemon wrote it into every device profile | count the report only when it changed on the tablet, for that tablet (985d235) |

Before and after, by test: the new tests for 1, 2 and 8 were run first against the old logic and
failed with the reported symptoms (for 1, `fps = 90 (was 30)` and `wifi_address = "" (was
"192.0.2.10:5555")` on an unchanged file; for 8, `auto` where `usb` had been chosen). Faults 3 to 7
have no before run: the old code paths need a running daemon and a device. For 6 and 7 the
evidence is the code and the five `ip:port` profiles in the real config.

### Result: the settings pages

What each page offered, before and after (headless Chrome, sample data):

| Case | Before | After |
| :-- | :-- | :-- |
| 10-bit, H.264 encoder | offered | hidden |
| 10-bit, NVENC HEVC | offered | offered |
| Position on GNOME Wayland | offered, and ignored by the daemon | hidden |
| Position on other desktops | offered | offered |
| App locking off | row on every device page; list under Advanced | nothing but the switch in Advanced |
| App locking on | list under Advanced | its own sidebar entry, and the device row |
| Video settings | under Settings > Modes > Extended Display | Settings > Video |

`uscreen doctor` no longer names a screen side on GNOME (6cac59a). The rest is a2fdd0e. The
README, docs and site pictures and the tour video were retaken from the new pages (9dc1c64).

### Result: Show Settings

Stacking order in the headless shell, with another window over the app, then the app started
again as the tray does:

| Build | Window afterwards |
| :-- | :-- |
| Before | unchanged underneath. The tray called `wmctrl`, which is not installed here and cannot raise a Wayland window; starting the app again opened a second window |
| Single instance, `show` + `set_focus` | second process exits, window still underneath |
| Single instance, `hide` then `show` if not focused | on top and focused, 3 runs of 3 (3afb2e0) |

A maximised window stays maximised, the size is kept, and a minimised window comes back. A window
that was not focused **can move**: GNOME places it afresh (moved to 200,40, it came back at 50,32).

### Checks

- Rust: 295 passed, 4 ignored before; 317 passed, 4 ignored, 0 failed after (host 301, desktop app 16).
  `cargo test --release -p uscreen` (the CI command): 301 passed, 4 ignored.
- `cargo doc --no-deps -p uscreen` with warnings as errors: clean. `cargo fmt --check` applied.
- `scripts/tests/settings_parity.py`: 0 differences. `npm run build` (type check and bundle): clean.

### Choices made, and how to undo each

| Choice | Why | Undo |
| :-- | :-- | :-- |
| Transport: the newer choice wins, computer or tablet | the same rule as the other settings (record 105) | revert 985d235 |
| A tablet's first report counts only if it is not `auto` | a default is not a choice | `report_transport` in `host/src/config/tablet.rs` |
| A setting picked on the tablet that its profile already pins now updates the pin (before, it was not saved at all) | otherwise it is lost at the next connect | `remember_push` in the same file |
| The global resolution is still set from the first slot's panel report | it is the start-up resolution | `remember_panel` |
| A save is refused while the config does not parse | losing every setting is worse than one refused change | revert 5624741 |
| A lock file `config.toml.lock` beside the config | the daemon and the desktop app both write | revert 5624741 |
| A tray mode switch also sets `pen_only` | it follows the mode | `set_global_mode` in `host/src/config/mod.rs` |
| Old `ip:port` profiles are left in place | deleting the owner's data is not the run's call | "Forget Device" removes those with the same model name |
| Position is hidden on GNOME, not removed everywhere | KDE, X11 and Hyprland do apply it | remove the two `gnome === false` blocks to drop it everywhere, or revert a2fdd0e |
| 10-bit is hidden by encoder only | the daemon does not know what the tablet can decode | `tenBitWorks` in `uscreen-pro-gui/src/lib/options.ts` |
| App lock switch stays in Advanced | a page that is hidden while off needs a way in elsewhere | revert a2fdd0e |
| Raising remaps the window | the only way found without the Shell extension | the `hide` line in `uscreen-pro-gui/src-tauri/src/lib.rs` |
| New crate `tauri-plugin-single-instance` 2.5.5 | Tauri's own plugin for this | revert 3afb2e0 |

No Android UI was changed, so there are no Material 3 deviations to note.

### Done, to do, bugs

**Done**: tray switches and device connects rewriting settings; preferred transport; hide 10-bit;
Position on GNOME; app locking page; Show Settings; video settings tab; docs, site, pictures.

**To do** (also in `docs/backlog.md`): the tablet checks above; `uscreen tune` from the app; 10-bit
decode support reported by the tablet; the tablet's sheet showing the transport in force.

**Bugs seen and not fixed** (record 110): a device with a saved profile can start a display on its
own; rediscovery can bring back a removed phone; a paused device can block teardown.

**For the owner**: five `ip:port` device profiles are still in the real config. "Forget Device" on
them removes them.

### Revert

Revert the pull request's merge commit, or one part by its commit above (newest first). The lock
file and the `tablet_transport` key are harmless to an older build.


## Not verified

- Nothing was installed (`./build-all.sh` was not run: the run may not touch the live install).
- Nothing ran against the tablet. To check: pick USB on the device page, apply, unplug and replug,
  and see that the page still says USB; switch modes from the tray and read the journal for
  `Config written`.
- Show Settings from the real tray with the installed app; only the headless shell was used, which
  has no keyboard or pointer.
- The new pages in the real Tauri window.
- Position on KDE, X11 or Hyprland: untouched, and never run.

## Sources

- [`experiments_and_findings/131_settings_that_would_not_stay.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/131_settings_that_would_not_stay.md)
