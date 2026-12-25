<!--
  README.md: the project's front page: what UScreen Pro is, how to install it, and what has been run.
  Owns the short overview; the complete feature table is docs/features.md, the details are on the documentation site (website/).
-->
<p align="center">
  <img src="docs/assets/screenshots/dark-settings-modes.png" alt="The UScreen Pro desktop app (sample data)" width="820">
</p>

<h1 align="center">UScreen Pro</h1>

<p align="center">
  Your Android tablet as a <b>second display</b>, a <b>laptop touchpad</b> and a <b>real pen tablet</b>, on Linux.
</p>

<p align="center">
  <a href="https://harshp2008.github.io/UScreen-Pro/"><b>Docs</b></a> ·
  <a href="#install">Install</a> ·
  <a href="docs/features.md">All features</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <a href="https://github.com/harshp2008/UScreen-Pro/actions/workflows/build.yml"><img alt="Build" src="https://github.com/harshp2008/UScreen-Pro/actions/workflows/build.yml/badge.svg"></a>
  <a href="https://github.com/harshp2008/UScreen-Pro/actions/workflows/installer.yml"><img alt="Installer tests" src="https://github.com/harshp2008/UScreen-Pro/actions/workflows/installer.yml/badge.svg"></a>
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue">
</p>

> **Alpha.** 1.3.0-alpha.1 is the first public release. It has been run on one setup: Ubuntu 24.04 with GNOME 46 on Wayland, and a Samsung Galaxy Tab S9 FE+. Expect rough edges; the pen is experimental. [Known shortcomings](https://harshp2008.github.io/UScreen-Pro/shortcomings/).

<a id="install"></a>

## Set up in three steps

1. **Install.** On Ubuntu 24.04, download `uscreen-pro_1.3.0-alpha.1_amd64.deb` from the [1.3.0-alpha.1 release](https://github.com/harshp2008/UScreen-Pro/releases/tag/v1.3.0-alpha.1), then:

   ```bash
   sudo apt install ./uscreen-pro_1.3.0-alpha.1_amd64.deb
   systemctl --user enable --now uscreen
   ```

   On other distributions take the tarball from the same page (or clone this repository) and run `./scripts/install.sh`: it detects your distribution, shows what it will install, asks before it does, and tells you if you need to log out. (`--dry-run` shows every command first.)
2. **Add your tablet.** Open UScreen Pro, press **Add device** and plug the tablet in. The app is installed on it and wireless is set up for you. You turn on USB debugging once; the wizard shows how.
3. **Use it.** Plug in whenever you like. If something looks off, run `uscreen doctor`.

Details: [Install](https://harshp2008.github.io/UScreen-Pro/install/).

## What Pro adds

- ✏️ **A pen that works.** A pressure tablet in drawing apps and a normal mouse everywhere else, switched per app (Dynamic: GNOME, experimental) or set by hand.
- 📋 **Cut, copy and paste from the pen.** Hold it still and a small menu opens at the tip.
- 🖱️ **A real touchpad.** Native swipes and pinch, palm rejection, right-click zone.
- ⚡ **Fast and smooth.** Tuned HEVC, steady frames, no ghost cursor.
- 🔋 **Battery care.** Dim when idle, battery saver when the computer is gone.
- 📶 **Wired or wireless.** USB and Wi-Fi, with a setup wizard. Tailscale is experimental.
- 🔄 **Self-updating.** The tablet app is reinstalled when it stops matching the computer.
- 🛟 **Helpful errors.** Each failure says what to do and has a button for it.
- 🧰 **New apps.** A desktop app with a device wizard and per-device settings, and a redesigned tablet app.

Every feature, with where it lives and whether it was run, is in [`docs/features.md`](docs/features.md).

<p align="center">
  <img src="docs/assets/screenshots/tour.gif" alt="A tour of the desktop app (sample data)" width="700">
</p>

## Measured

UScreen Pro next to the original UScreen 1.2.22, on one laptop (Intel, GNOME 46) and one tablet (Galaxy Tab S9 FE+) over USB at 1472×920, 90 Hz; medians of three runs:

| | Original | UScreen Pro |
| --- | --- | --- |
| Frames a second, still screen / window moving | 4.8 / 73 | 66 / 78 |
| Cursor pictures a second | 59 | 69 |
| Latency, encode to screen, p50 / p95 | 15.0 / 21.8 ms | 16.7 / 22.1 ms |
| Tablet app CPU (% of one core) | 80 | 122 |
| Picture after replugging, still screen | none within 30 s | 3.6 s |

Pro is smoother and comes back faster; it costs more tablet CPU and, at the median, 1.7 ms. Method, the rest of the figures and what they do not show: [Benchmarks](https://harshp2008.github.io/UScreen-Pro/project/benchmarks/).

## Status

**1.3.0-alpha.1, an alpha.** Run on **Ubuntu 24.04, GNOME 46, Wayland** with a Galaxy Tab S9 FE+ and its S Pen, including pen pressure in Krita. **Not verified:** other computers and tablets, Tailscale and QR pairing. The screenshots are the app's sample data, not a connected tablet.

**Not released yet** ([record 134](experiments_and_findings/134_tablet_flashes_and_keep_alive_split.md)): the fix for the grey bands' cause (a failed encoder test no longer changes the config) and "Keep alive display" split into an after-unplug choice (remove, keep N minutes, keep) and a rule for when the tablet's app is in the background. Tested by unit tests and in a headless GNOME Shell, not yet on the tablet; the live numbers in that record were taken on 1.3.0-alpha.1 (v8f63253).

## Credits

UScreen Pro started from **[UScreen](https://github.com/majmichu1/UScreen)** by majmichu1 and keeps its idea, its virtual-display capture and its adb link. The desktop app, the tablet app, the input engine and the installer are new, and most of the rest has been reworked. MIT licence, see [`LICENSE`](LICENSE) and [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md). Contributing: [`CONTRIBUTING.md`](CONTRIBUTING.md). How the pieces fit: [`docs/architecture/overview.md`](docs/architecture/overview.md); adding a desktop or distribution: [`docs/architecture/platform-modularity.md`](docs/architecture/platform-modularity.md).
