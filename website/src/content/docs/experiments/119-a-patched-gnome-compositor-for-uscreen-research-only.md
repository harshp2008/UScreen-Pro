---
title: "119 A patched GNOME compositor for UScreen (research only)"
sidebar:
  order: 80
  label: "119 A patched GNOME compositor for UScreen (research only)"
---

Date: 18 December 2026, 17:49 to 18:40 IST. Machine: Main laptop (Ubuntu 24.04.5, GNOME Shell
46.0-0ubuntu6~24.04.18, mutter 46.2-1ubuntu0.24.04.18, Xwayland 23.2.6, Wayland session). Research
only: nothing on the laptop was installed, built, restarted or changed. The display layout was not
touched. Mutter and KWin source were read from their GitHub mirrors (gitlab.gnome.org was not
reachable from the research machine): mutter tag `46.2` and `main` at 41875922d (14 Dec 2026), KWin
`master` at bd09b46 (17 Dec 2026).

| Field | Value |
| :-- | :-- |
| **ID** | 119 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | do not run a patched compositor yet; move UScreen onto GNOME's own virtual monitor first, then patch only what the API cannot do. |
| **Raw results** | not recorded |

## What was tested

Follows records 117 and 118 (drag stutter = GNOME's scale rule plus heat; tablet at 1472x920 scale 1
removes the spike).

### What the owner asked (18 Dec, 17:43 to 17:53 IST)

1. Build a modular, switchable set of changes on top of GNOME's compositor (mutter), so each change
   can be turned off and carried to new Ubuntu versions without rewriting it. First the scale rule
   behind the drag lag, then hooks for UScreen inside the compositor, and later more freedom for a
   development setup.
2. Upgrade to Ubuntu 26.04 first if ROS 2 and Gazebo are fine there. His decision; research only.
3. What work could move to the tablet, whose chip is mostly idle? Is the cross-screen mouse lag part
   of the same problem?
4. Research first; when to commit to a compositor change is decided later.

### Short answer

Verdict: do not run a patched compositor yet; move UScreen onto GNOME's own virtual monitor first, then patch only what the API cannot do.


- **The scale rule is one small spot.** Mutter picks a window's drawing scale in one function,
  `meta_window_find_highest_scale_monitor_from_frame_rect()`, called from two places in
  `src/core/window.c`. Every user of the scale (Wayland preferred scale, fractional scale,
  window actor alignment, output transform) reads the stored result. A "use the screen that holds
  the window's centre" rule is about 10 lines, about 45 with an on/off switch and hysteresis.
  GNOME `main` has the same structure, so the patch carries forward.
- **But the rule alone does not remove the spike.** It moves the one re-render per crossing from
  "first pixel touches the tablet" to "centre crosses", and stops windows that are mostly on the
  laptop from rendering at 1.75x. The re-render itself (record 118: about 1 to 2 s of one CPU core)
  still happens once per crossing. A second variant, "switch scale after the drag ends", would keep
  the drag itself smooth and pay the cost once after the drop.
- **Most UScreen hooks already exist in GNOME 46, with no patch.** Mutter's own virtual monitor
  (`org.gnome.Mutter.ScreenCast.RecordVirtual`) gives copy-free GPU frames (DMA-BUF), the changed
  areas of each frame, and the cursor's picture and position as separate data, sent even when only
  the cursor moved. Today UScreen uses EVDI, and mutter copies every tablet frame on the CPU into it
  ("Failed to initialize accelerated iGPU/dGPU framebuffer sharing", records 56, 115). That copy
  is on GNOME's main thread, which is the thread that spikes in record 118.
- **Ubuntu 26.04 is fine for ROS.** ROS 2 Lyrical Luth (May 2026, supported to May 2031) is Tier 1
  on Ubuntu 26.04, and Gazebo's own table recommends Lyrical with Gazebo Jetty on 26.04. 26.04
  ships GNOME 50 and is Wayland-only for the Ubuntu desktop. Jazzy with Gazebo Harmonic stays the
  24.04 pairing.
- **KDE's KWin uses the screen under the window's centre** for a window's scale, so it behaves like
  Windows. Switching desktop is a much bigger change than one patch.
- **Pick:** do not run a patched compositor yet. First move UScreen onto GNOME's own virtual
  monitor in a branch (no compositor change, removes the CPU copy), keep the 1472x920 tablet mode
  from record 118, and measure. Build the patch repo only for what the API cannot do: the scale
  rule, and later a faster cursor feed if measurements show the need.

### Where mutter picks a window's scale



### GNOME 46.2 (what Ubuntu 24.04 runs)

- `src/backends/meta-monitor-manager.c:3478`
  `meta_monitor_manager_get_highest_scale_monitor_from_rect()`: loops over all logical monitors and
  returns the one with the highest scale whose rectangle intersects the window. One touching pixel
  is enough.
- `src/core/window.c:971` `meta_window_find_highest_scale_monitor_from_frame_rect()`: calls it with
  the window's frame rectangle.
- Called at `window.c:1119` (window first managed) and `window.c:3802-3809` in
  `meta_window_update_monitor()` (every move or resize). When the result changes, mutter emits
  `highest-scale-monitor-changed`.
- Readers: `meta-wayland-surface.c:1439` (`get_highest_output_scale`, sent to the app as
  `wp_fractional_scale_v1.preferred_scale` in `meta-wayland-fractional-scale.c:146-159` and as
  `wl_surface.preferred_buffer_scale` at `meta-wayland-surface.c:2457-2460`), `:1470` (output
  transform), `meta-wayland-shell-surface.c:155` (signal), `meta-window-actor-wayland.c:128` and
  `:677` (pixel alignment of the window actor), `meta-surface-actor-wayland.c:196` (surface actor
  scale).
- For comparison, the window's main monitor (`window->monitor`) comes from
  `meta_monitor_manager_get_logical_monitor_from_rect()` (`meta-monitor-manager.c:3426`): the
  monitor holding the window's centre, else the one with the largest overlap. That is already the
  "mostly on" rule.

### GNOME main (December 2026)

Same design: `window.c:1128` (find), `:1267-1277` (manage), `:4282` `meta_window_update_monitor()`
ends with `g_set_object (&window->highest_scale_monitor, ...)` and the same signal. New since 46:
Xwayland surfaces also listen to the signal (`meta-xwayland-surface.c:133-137, 212`) and drag icons
use the highest-scale helper directly (`meta-wayland-dnd-surface.c:152`).


## Result

### What a "mostly on" patch changes

- Replace the find call in the two places with a policy function: stock rule when the switch is
  off; `window->monitor` (centre, else largest overlap) when on; optional hysteresis (switch only
  when the new screen holds, say, 60 % of the window) so a window parked on the border does not
  flip scales back and forth. About 10 lines of logic, about 45 with the switch.
- **Fractional scaling:** unchanged mechanism. Chrome still gets `preferred_scale` 1.0 or 1.75; it
  just gets 1.75 later. While the window is mostly on the laptop, the part on the tablet is drawn at
  1x and stretched, so it looks soft there until the centre crosses (Windows does the same).
- **Moment of the switch:** mid-drag, when the centre crosses. The re-render spike is still there,
  once per crossing, just later. A "switch after the drag ends" variant (hold the old scale during
  an interactive move, apply it on release) would move the spike to a moment when nothing is
  moving. Both can be options of the same patch.
- **Xwayland:** in 46, X11 apps are drawn at 1x and scaled up by mutter, so the patch does not
  change them. In 47 and later, Xwayland surfaces also read this monitor, so the patch affects them
  too; that needs a check when porting.
- **Not affected:** window placement, which monitor the window belongs to for workspaces and
  maximise (that is `window->monitor`, already centre-based).

Upstream has tracked the early switch since 2021 (mutter issue 1986, "GTK windows change scale too
early when dragging between monitors"); no merge request changing the rule was found.

### UScreen hooks: what GNOME 46 already gives

Read from `data/dbus-interfaces/org.gnome.Mutter.ScreenCast.xml` and
`src/backends/meta-screen-cast-*.c` at 46.2.

| Need | Already in GNOME 46 (no patch) | What a patch would add |
|---|---|---|
| Virtual monitor | `RecordVirtual` makes a real monitor in the layout; `is-platform` (API v3) treats it as a monitor, not as screen sharing | Nothing needed. Fixed mode lists ("modes") arrive only in GNOME 50; in 46 size and refresh rate come from the PipeWire format (`max_framerate`, `virtual-stream-src.c:584-630`) |
| Copy-free frames | PipeWire buffers of type DMA-BUF (`stream-src.c:1188, 1322-1368`); VAAPI can encode them directly | Nothing for the virtual monitor. The EVDI path cannot be made copy-free inside mutter: EVDI has no GPU render device, so mutter falls back to a CPU copy |
| Changed areas | `SPA_META_VideoDamage` filled from the redraw region (`stream-src.c:691`, `maybe_add_damaged_regions_metadata`) | Nothing |
| Cursor without the debug flag | `cursor-mode` 2 = metadata: picture and position as `SPA_META_Cursor`, and cursor-only updates with no new frame (`virtual-stream-src.c:137`, `CURSOR_ONLY` flag) | A direct, per-input-event cursor feed (for example a small socket) would only help if the PipeWire cursor updates turn out slower than the EVDI cursor events UScreen uses now. Measure first |
| Input | `org.gnome.Mutter.RemoteDesktop` can drive pointer and touch on a stream's monitor | Nothing for now (UScreen already injects input its own way) |
| Scale of the virtual monitor | It is a normal logical monitor, so it should accept a scale through the usual monitor config call; not tested | Nothing expected |

So the large UScreen gains (no CPU copy on GNOME's main thread, less heat, cursor and damage as
data) need a new UScreen capture helper, not a patched compositor. The helper contract is already
neutral (`docs/architecture/platform-modularity-plan.md`: NV12 frames into a FIFO; a screencast
source would be a second helper with the same FIFO and CLI), and record 17 already listed this
route. Risks of that route, not yet tested: the virtual monitor exists only while UScreen's D-Bus
session lives (windows on it move back if the daemon dies); the layout position must be restored
on each connect; GNOME shows the screen-sharing indicator unless `is-platform` is set.

### Maintenance plan for a patch repo (if he goes ahead)

- **Repo:** a new repo, for example `mutter-user-patches`, separate from UScreen. One quilt patch
  per feature in `patches/`, a `series` file, a short README per patch (what, why, switch name,
  how to test, which upstream code it touches).
- **Switches:** each patch adds one entry to mutter's existing experimental-features list
  (`org.gnome.mutter experimental-features`, parsed in `src/backends/meta-settings.c`), for example
  `user-centre-scale`, `user-scale-after-drag`. Off by default, so the patched build behaves like
  stock until a switch is set, and switches can change live with `gsettings` (no logout). Stock
  mutter only logs "Unknown experimental feature" for an unknown name and ignores it, so the same
  settings are harmless after going back to stock.
- **Build:** `apt-get source mutter` for the exact installed version, drop the patches into
  `debian/patches`, add a version suffix such as `46.2-1ubuntu0.24.04.18+harsh1`, build with
  `dpkg-buildpackage -b` inside a clean Ubuntu 24.04 container. Building on the laptop is heavy
  (and the laptop throttles at 97 to 101 °C), so a GitHub Actions runner on ubuntu-24.04 building
  the .debs is the lighter option. Before installing, test in a nested session from the build
  directory (`gnome-shell --nested --wayland` in 46; `--devkit` in 47 and later).
- **Install and fallback:** a local apt repo with pinning (`Pin-Priority: 1001` for the local
  origin on the mutter packages: `libmutter-14-0`, `gir1.2-mutter-14`, `mutter-common`,
  `mutter-common-bin`) and the same packages left out of unattended upgrades, so Ubuntu's next
  mutter does not silently replace the patched one. Stock and patched libmutter install to the same
  paths, so both cannot be installed at once. Fallback = all switches off (live), or a saved copy
  of the stock .debs plus a one-line downgrade script that can be run from a text console
  (Ctrl+Alt+F3) if the session will not start. A separate "patched" login entry with its own
  library path may be possible but is unproven, because GNOME 46 starts the shell through a
  systemd user unit.
- **Rebasing:** Ubuntu has shipped 18 mutter updates to 24.04 in 27 months (46.2-1ubuntu0.24.04.1
  on 28 Jun 2024 to .18 on 22 Sep 2026, read from the installed changelog), about one every six
  weeks, and 4 in 2026. Each is a few small Debian patches; one (.16, June 2026) touched
  `window.c`. A small, well-placed patch usually reapplies with `quilt push -a`; a script can check
  for a new Ubuntu mutter, rebuild, and stop on conflict. For 26.04 (mutter 50), the scale patch
  goes onto the same function shape in `main` (`g_set_object` instead of a plain assignment).

### Ubuntu 26.04

- ROS 2 Lyrical Luth: Tier 1 on Ubuntu 26.04 (amd64, arm64) and Windows 11; supported to May 2031
  (Open Robotics release announcement). The docs.ros.org platform page was not readable from here
  (bot check), so the announcement was used.
- Gazebo: gazebosim.org's ROS installation page recommends Lyrical with Gazebo Jetty on Resolute
  26.04 for new users; Jazzy with Harmonic stays the 24.04 pairing; Jetty with Jazzy is not
  supported.
- Ubuntu 26.04 LTS release notes: GNOME 50, Ubuntu desktop session Wayland-only, fractional scaling
  on by default. When upgrades from 24.04 open was not stated on the page read.
- For his college robotics course, the course's own ROS version decides: if it uses Jazzy, 24.04
  stays the match. Not checked.

### KDE KWin

KWin (`src/window.cpp:3451`) sets a window's "move-resize output" to `outputAt(geometry.center())`,
and `updateNextTargetScale()` (`:4523`) sends that output's scale to the app. So a window switches
scale when its centre crosses, like Windows and like the proposed patch. A KWin developer notes in
KDE bug 448792 that a window cannot be drawn at two scales at once on Wayland, so the part on the
other screen is always stretched. Switching his desktop to KDE would change far more than this one
rule (extensions, spawn-at, dock, UScreen's GNOME-specific parts).

### What can move to the tablet

Can move (or already has):

- **Drawing the cursor:** already done (records 107 to 116; laptop-to-tablet gap p50 about 11 to
  13 ms). A faster feed straight from the compositor is only worth a patch if measurements show the
  cross-screen moment is slow; not measured yet.
- **Upscaling:** the laptop can render the tablet's screen at fewer pixels (record 118 mode D,
  1472x920 at scale 1, or a middle size such as 1830x1144 at 1.25x) and the tablet's GPU stretches
  it to 2560x1600. A sharpening upscaler (a small GPU shader in the app) could win back some of the
  sharpness the plain stretch loses. Not built.
- **Decoding:** already on the tablet's hardware decoder.

Cannot move:

- **App drawing:** Chrome and every other app draw on the laptop, into the laptop's memory. The
  tablet could only draw them if the apps ran there or sent drawing commands instead of pixels
  (like a remote display protocol), which general Linux apps do not do.
- **Composing windows and the scale re-render:** happen in mutter and in the app, on the laptop.
- **Encoding:** has to happen where the frames are.

The cross-screen mouse lag he notices may have two parts: the pointer handover itself (the tablet's
arrow starts from the first cursor event after the crossing) and, when a window is dragged, the
re-render spike from section 1. Only the second was measured (records 117, 118).

### Effort and risk

| Step | Effort (rough) | Risk |
|---|---|---|
| UScreen virtual-monitor helper (ScreenCast + PipeWire + VAAPI DMA-BUF) | 4 to 8 Claude Code runs | Medium: new capture path; EVDI stays as fallback |
| Scale patch (centre rule + after-drag variant + switch) | 1 to 2 runs, plus nested tests | Low in code, but any mutter bug ends the whole session |
| Patch repo, packaging, pinning, rollback script, CI build | 2 to 4 runs | Medium: a bad install can stop GNOME from starting; text-console rollback needed |
| Each Ubuntu mutter update | Minutes if the patch applies; one run on conflict | Ubuntu updates land about every six weeks |
| Upgrade to 26.04 | His time, plus re-testing UScreen, extensions, spawn-at | GNOME 46 to 50 changes extension and mutter APIs |

### Decisions for the owner

1. Order: UScreen virtual-monitor helper first (no compositor change), or the scale patch first.
2. Scale rule variant: switch when the centre crosses, or after the drag ends, or both as options.
3. When to upgrade to 26.04 (before or after college starts), and which ROS version his course uses.

### Sources

- Mutter source, GitHub mirror of GNOME/mutter: tag 46.2 and main 41875922d (files and lines above).
- KWin source, GitHub mirror of KDE/kwin: master bd09b46, `src/window.cpp`, `src/workspace.cpp:1275`.
- Installed changelog: `/usr/share/doc/libmutter-14-0/changelog.Debian.gz` on the laptop.
- https://discourse.openrobotics.org/t/ros-2-lyrical-luth-released/55021
- https://gazebosim.org/docs/all/ros_installation
- https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/
- https://gitlab.gnome.org/GNOME/mutter/-/issues/1986
- https://bugs.kde.org/show_bug.cgi?id=448792
- Records 17, 56, 104, 115, 117, 118 in this folder.

### Owner decision (18 Dec 2026, 18:05 IST / 12:35 UTC)

- Decision 1 answered: UScreen moves to GNOME's built-in virtual screen (ScreenCast RecordVirtual) first. EVDI stays as the fallback for other Linux setups ("better support on Ubuntu/GNOME, mediocre elsewhere").
- He stays on Ubuntu 24.04 for now and wants it made as livable as possible: guard against RAM and CPU filling up, and make UI size and scroll feel the same on both screens (scale differences).
- No compositor patch work for now. Decisions 2 (when the scale switches) and 3 (when to move to 26.04) stay open.
- The virtual-screen work belongs to the UScreen thread, not this research record.


## Not verified

- No patch was written or built, nothing was installed, and the virtual-monitor route was not
  tried on the laptop (it would add a monitor to his layout).
- Whether a `RecordVirtual` monitor accepts a fractional scale, and how fast its cursor updates
  are, were read from source, not tested.
- How much of record 118's GNOME main-thread spike is the EVDI CPU copy, versus importing Chrome's
  new buffers, was not separated.
- The separate login entry for a patched build was not tried.

## Sources

- [`experiments_and_findings/119_patched_compositor_research.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/119_patched_compositor_research.md)
