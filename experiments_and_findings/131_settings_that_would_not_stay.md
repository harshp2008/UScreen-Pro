# 131: Settings that would not stay (tray switches, preferred transport, settings pages)

**Date**: 2026-12-25, from 06:34 IST
**Branch**: `fix/settings-persistence` (from `main` at 47014e9)
**Verdict**: in progress

Unattended work-queue run `uscreen-config-bugs`. The tablet was not used: this is config code.

## Machine and tools

| | |
| :-- | :-- |
| Laptop | main laptop, hostname `harsh` |
| CPU | Intel Core Ultra 7 155H, 16 cores, 22 threads |
| RAM / swap | 22 GiB / 8 GiB |
| GPU | Intel Arc Graphics (Meteor Lake-P) |
| OS | Ubuntu 24.04.5 LTS, GNOME Shell 46.0 (Wayland), kernel 7.0.0-56-generic |
| Tools | rustc 1.98.1, cargo 1.98.1, node 24.24.0, npm 11.21.3 |
| Load at start | load average 2.3 / 4.6 / 6.1, swap in use, several other Claude runs |

No timing or frame-rate measurement was taken, so `QUIET` was not used.

## Done, to do, bugs

**Done**
- Task 1, tray switches and device connects rewriting settings: five commits, tests.
- Task 2, preferred transport: fixed in the daemon and desktop app, tests.

**To do**
- Task 3, backlog UI items. Website page and index row. README, backlog, changelog. Draft PR.

**Bugs**: see "What was wrong".

## What was tested

Record 112 reported that every tray mode switch logged `Config written: fps = 60 (was 90), ...,
wifi_address = "" (was "192.168.1.6:35049")`, and that a preferred transport of USB went back to
`auto`. The sources of both were traced through every place that writes `config.toml`. The
laptop's own journal and config file were read (not changed): the config held six device
profiles, five of them keyed by an `ip:port` address.

Tests ran with `HOME` and `TMPDIR` inside the worktree's ignored `target/` directory, so none
could reach the real config. Baseline on 47014e9: 295 passed, 4 ignored, 0 failed (host 281,
desktop app 14).

## Result: what was wrong, and the fix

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
"10.0.0.2:5555")` on an unchanged file; for 8, `auto` where `usb` had been chosen). Faults 3 to 7
have no before run: the old code paths needed a running daemon and a device. For 6 and 7 the
evidence is the code and the five `ip:port` profiles in the real config.

The settings parity check (`scripts/tests/settings_parity.py`) reports 0 differences.

## Choices made, and how to undo each

| Choice | Why | Undo |
| :-- | :-- | :-- |
| Transport: the newer choice wins, computer or tablet | the same rule as the other settings (record 105) | revert 985d235 |
| A tablet's first report counts only if it is not `auto` | a default is not a choice | `report_transport` in `host/src/config/tablet.rs` |
| A setting picked on the tablet that its profile already pins now updates the pin (before, it was not saved at all) | otherwise it is lost at the next connect | `remember_push` in `host/src/config/tablet.rs` |
| The global resolution is still set from the first slot's panel report | it is the start-up resolution | `remember_panel` |
| A save is refused while the config does not parse | losing every setting is worse than one refused change | revert 5624741 |
| A lock file `config.toml.lock` beside the config | the daemon and the desktop app both write | revert 5624741 |
| Old `ip:port` profiles are left in place | deleting the owner's data is not the run's call | "Forget Device" removes those with the same model name |

## Not verified

- Nothing was installed, and nothing ran against the tablet. To check on the tablet: pick USB on
  the device page, apply, unplug and replug, and see that the page still says USB; then switch
  modes from the tray and read the journal for `Config written`.
- The tablet's own settings sheet still shows the tablet's choice, which can differ from the one
  in force when the newer choice was made on the computer. Showing it needs an app change.
- `uscreen tune` still looks a profile up by adb serial, so over Wi-Fi it asks for `--serial`.

## Revert

`git revert 985d235 9ad57dc 5624741 3b37105 1d942b9` (newest first).
