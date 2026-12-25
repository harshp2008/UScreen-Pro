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
- **Find my mouse (Harsh's idea, 18 Dec 2026, record 124).** Like PowerToys' Find My Mouse on Windows: tap a key (Ctrl twice, or a shortcut) and every screen darkens except a bright circle around the pointer, so it is easy to spot on a big desk of screens. It must work on the tablet too, where the cursor is drawn by the tablet app, so the tablet can draw its own dim layer and circle at the cursor position it already receives. GNOME's built-in Locate Pointer (Settings > Accessibility, tap Ctrl) does show on the tablet (record 124 measured a ring growing to about 66 tablet pixels and fading in under a second), but it is small and quick; this would be bigger and stay until the mouse moves.

## Display
- Display mode with hardware cursors: the cursor stays on the previous screen (experiment 56). Software cursors are used today.
- **Native GNOME screen as a choice next to EVDI (Harsh, 18 Dec 2026, records 122, 124 to 126).** Let the user pick the screen type: EVDI (today's default, needs the kernel module) or GNOME's own virtual screen (Mutter ScreenCast `RecordVirtual`, no kernel module, no log out). EVDI stays the default until the native screen proves better on the full path to the tablet. What the tests found on GNOME 46.2: ask GNOME for about 240 frames a second in GPU memory and send the newest frame on UScreen's own 90 Hz timer. That gave 88.7 fps against EVDI's 89.3 on the same moving picture, gnome-shell at 20 % of a core against 25 %, and a pointer move reached the receiver in about 2 ms (record 126). Asking for 60 or 90 gives only about two thirds of that, because each virtual-screen frame takes a full refresh interval plus 4 to 8 ms (records 125, 126). On GNOME 50 use the new `modes` property with a `refresh-rate`, and test whether the receiver-driven paint clock removes the need to over-ask. Still to measure: end-to-end time to the tablet's screen, a still screen, long runs (heat, battery). Other desktops keep EVDI.
  - *How it should look to the user (Harsh, 18 Dec 2026):* offer the native choice only where the desktop has it. That depends on the desktop, not the distribution: GNOME on Wayland has it (Ubuntu, Fedora, Arch with GNOME and so on); KDE, Sway, Hyprland and X11 don't, and see only EVDI. An opt-in "Auto-pick the screen type" setting lets UScreen choose between EVDI and native, off by default. The best-settings test (`uscreen tune`, command line only today; it tries encoder, 10-bit, quality and bitrate and keeps the lowest lag that holds 90 % of the frame rate) should also try EVDI against native when native is offered.
  - *Which settings carry over (from the code, 18 Dec 2026):* encoder, bitrate, quality, 10-bit and the VA-API device are ffmpeg settings fed raw frames (`capture/spawn.rs`), so they work the same once native frames go into that ffmpeg. Resolution, auto-resolution, interface scale, position and everything set on the tablet (touch, pen, touchpad, dimming, theme, stats) don't depend on EVDI. These need new work: the in-helper H.264 VA-API encode (`capture/helper.rs`, reads EVDI frames directly), stream scale and Max Performance Mode (both done inside `evdi_helper`), pen and touch mapping (today matches EVDI's connectors; the native screen is `Meta-N` with a serial that changes each session, `input/mapping.rs`, `desktop/gnome/display.rs`), the software-cursor workaround (needed only for EVDI; native can draw the cursor into frames or send its position), the DRM card choice (EVDI only), and keep-screen-alive-when-locked (EVDI's power state; native behaviour when the laptop locks not tested).
- **Later: patch GNOME's virtual-screen timing (Harsh, 18 Dec 2026, record 126).** A small mutter change so a virtual screen paints once per refresh interval instead of an interval plus its paint time, so asking for 90 gives 90. Belongs with the patched-compositor project (his own switchable mutter patches). Record 126 found that letting slightly early frames through would not help much; the change is in how the virtual screen's paints are timed. Needs his go-ahead before any GNOME build work.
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

## Device as a peripheral (Harsh's ideas, 18 Dec 2026)
Ideas only, not started. Other screen-sharing apps do these well even where their picture is worse.
- **Use the phone or tablet camera as the laptop's webcam.** Android 14 and later can act as a plain USB webcam by itself (Developer options or the USB menu, where the maker allows it); scrcpy already brings an Android camera onto Linux as a video device. UScreen Pro could offer a "use this device's camera" switch over the link it already has.
- **Use the device's mic and speaker.** The same idea for sound: the device's mic as a laptop input, its speaker as a laptop output (scrcpy shows mic capture works; the speaker way would need our own audio stream).
- **Share what is plugged into a hub on the tablet.** A normal USB hub can't be shared by two hosts: whoever the hub is plugged into owns every device on it, and the extra USB-C port on hubs like the Portronics one is a power input for charging, not a second data link. So a pen drive on a hub on the tablet belongs to the tablet. The way to reach it from the laptop is for the tablet to share its files over UScreen's existing secure link (or the network). The other option is a USB switch box that moves the hub between the two, one at a time.

## Tablet app look (Material 3 Expressive, Harsh, 25 Dec 2026, record 133)
- **Bring the tablet app to Material 3 Expressive with the green brand colour.** Record 133 lists 27 gaps with file:line, in four steps: (1) a full colour scheme from the green seed (today the unset roles fall back to M3's baseline purple), the M3 shape scale and material3 1.5.0 stable; (2) the baseline type scale and the 73 literal text sizes; (3) connected button groups for single-choice options, the loading indicator, theme motion springs, 48 dp touch targets; (4) a top app bar, open list groups and two panes for settings on the tablet, then predictive back. Steps 2 and 4 wait for Harsh's answers to record 133's Q1-Q3.

## Installer
- Polish the text interface (progress, per-part status, retry a failed part).
