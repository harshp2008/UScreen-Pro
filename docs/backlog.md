<!--
  docs/backlog.md: work that was agreed for later, by area. Nothing here is started unless it says so.
  Owns the list of future work; what was done is in CHANGELOG.md.
-->
# Backlog

Things we agreed to develop later, roughly by area. Nothing here is started unless it says so.

## Testing and verification
- **Camera rig for the ghost cursor.** A phone on a stand photographs the laptop screen over `adb`; a vision model answers "is there a second cursor?" (opt-in, nothing leaves the machine unless the script is run). Accuracy on a faint arrow is untested. The software-only scanout capture was dropped (experiment 103).
- **Headless real-compositor tests in CI:** run GNOME's compositor headless to test the Shell extension and the pen menu without a person.
- **Nightly VM matrix** per distribution for the EVDI kernel-module build (slow, so not per commit).
- **Installer: ask the running extension for its loaded version,** so a re-run after an install without log out still says a log out is needed.
- Test the migrated release, packaging and CI pipeline (written but never run).

## Pen and input
- Tier 2 text-field detection (AT-SPI) so the pen menu stops offering Paste over blank page space.
- A desktop-app control for `pen_click_hold_ms`; a configurable click-zone size; a smooth exit from the click zone (no jump).
- Make a silent pen-style change from the tablet app visible or harder to do.
- Pointer snapping to whole pixels exists for GNOME only; check KDE, Sway and X11 for their own ghost behaviour.

## Display
- Display mode with hardware cursors: the cursor stays on the previous screen (experiment 56). Software cursors are used today.
- Build upstream EVDI for the newest kernels where the distribution's package is too old; watch Ubuntu's fix (bug 2133812).

## Environments
- Backends for KDE, Sway/wlroots and plain X11 beyond "generic"; per-GNOME-version handling in the Shell extension.
- "Dynamic" pen mode (stored as `auto`) is experimental and tested only on GNOME / Ubuntu.

## Desktop app and tray (Harsh's list, 18 Dec 2026, record 112)
- **Show settings brings the open window to the front.** Today the tray finds the app already running and asks it to raise, but the window can stay behind other windows.
- **Frame rate that adapts to the link.** Don't push 90 fps over Wi-Fi when the link can't keep up (he idles around 70 to 80 fps on Wi-Fi): lower the rate when frames queue up, raise it again when they don't.
- **Check for updates.** It already asks this repo (`harshp2008/UScreen-Pro`), but the repo has no published release yet, so GitHub answers 404 and the check finds nothing. Fix with the first release, and say "no release published yet" instead of failing quietly.
- **Make the video settings easy to find.** Quality, Bitrate ceiling and 10-bit colour live under Settings > Video and encoding (and per device under Display & video); he couldn't find them. Also add the auto-optimise mode there.
- **Hide 10-bit colour when it can't work.** It only applies to HEVC with a 10-bit capable encoder and tablet; with H.264 (his setup) it does nothing, so it should not be offered.
- **Remove "Position: left/right".** The tablet's place should come from GNOME's display arrangement (Settings > Displays) or our own arrangement tool, not a separate setting that can disagree with it (his says left, the tablet sits on the right).
- **App locking in its own menu,** and hidden entirely while it is switched off.
- **Preferred transport doesn't stick.** He chose USB and pressed Apply, but the tablet still reports `auto` and the laptop's profile still says `auto` (record 112).
- **Tray mode switches rewrite unrelated settings** (fps, Wi-Fi address) in the config file (records 110 and 112).

## Installer
- Polish the text interface (progress, per-part status, retry a failed part).
