<!--
  CHANGELOG.md: release notes, newest first, one section per version.
  Owns what changed between releases; comment-only and documentation changes do not need an entry.
-->
# Changelog

Full notes for each version are on the
[releases page](https://github.com/harshp2008/UScreen-Pro/releases); versions up to
1.2.12, before UScreen Pro split off, are on
[upstream UScreen's](https://github.com/majmichu1/UScreen/releases).

## Unreleased

Grey bands on the tablet and "Keep alive display" in two (record 134):

- A failed encoder test at start-up (VA-API not ready yet, as after a GNOME Shell crash) no longer
  saves the fallback encoder to the config for good. The working one stands in for that run, and the
  chosen one is tried again when a tablet connects. This is what had switched the stream to 14-slice
  libx264, and each grey band on the tablet was one of those slices.
- "Keep alive display" is now two settings. After the tablet is unplugged: remove its screen, keep
  it for 1 to 120 minutes, or keep it until the tablet comes back. While the tablet is plugged in but
  the UScreen app is not on its screen: keep the screen, or remove it so its windows move to the
  laptop and come back with the app. Both can be set per device; the second also on the tablet.
- The tablet app tells the computer when it leaves the screen and comes back (`app_visibility`).
- Keep-alive changes apply at once, without Apply.

Settings that stay, and settings pages that show what works (record 131):

- Connecting a device no longer rewrites the global settings, and over Wi-Fi no longer adds a new
  profile named after the address or ignores the device's own settings.
- A preferred transport picked on the computer is no longer undone when the tablet connects.
- The daemon keeps settings it does not know (the Tailscale addresses were lost on every save), never
  writes over a config file it cannot read, and no longer reverts changes made while it was busy.
- The "Config written" log line lists only what really changed.
- "Show Settings" in the tray brings the open window to the front.
- Video settings have their own tab. 10-bit colour is offered only with NVENC HEVC, Position is gone on
  GNOME (which places the screen itself), and App locking has its own page while it is switched on.

## 1.3.0-alpha.1 — 2026-12-25

The first public release of UScreen Pro. **It is an alpha**: run on one setup (Ubuntu 24.04, GNOME 46
on Wayland, Samsung Galaxy Tab S9 FE+), and the pen is experimental.

For this release (records 127 to 129):

- The tablet app has its own ID, `com.harshp2008.uscreenpro`, so it installs next to the original
  UScreen's app; the Linux packages are named `uscreen-pro` and replace a package named `uscreen`.
- The update check sees alpha releases.
- When the tablet's screen goes away (stopped, crashed or unplugged) the laptop's own screen becomes
  the main screen again, top bar included; Super+P used to leave it without one.
- A very busy moment at start could switch Max Performance Mode off until the next restart.
- The release's capture helper encodes the video itself where FFmpeg 6 is present (Ubuntu 24.04), as a
  build from source does; a portable one is used elsewhere.
- Measured next to the original UScreen 1.2.22: see Benchmarks.

Wi-Fi, pairing and the picture (records 109 to 119):

- Wi-Fi uses Android's secure wireless debugging; the link to a second transport stands by, so pulling
  or plugging the cable hands over without stopping the stream, with a choice of what the tablet shows.
- The phone or tablet asks before it is used as a screen, and has a Disconnect button.
- Cursor fixes: the tablet draws the arrow under GNOME's hardware cursor, keeps pointer pictures that
  arrive early, and no longer guesses past the newest move.
- A picture with fewer pixels than the tablet's screen is sharpened on the tablet (on by default).

Smoother second screen, cursor and tray (record 107, 17 December 2026; measured on a Samsung SM-X616B
over Wi-Fi on an Intel Meteor Lake laptop):

- The tablet draws the mouse cursor itself from the cursor position and shape the daemon already
  receives, between moves too, so the laptop no longer needs the software cursor
  (`MUTTER_DEBUG_DISABLE_HW_CURSORS=1`) that left cursor trails on its own screen.
- With the h264_vaapi encoder the EVDI helper now encodes H.264 itself, straight from its capture
  buffers: no raw frame goes through the FIFO and no GPU upload copy is made. On by default when the
  helper was built with libavcodec; `USCREEN_HELPER_ENCODE=0` turns it off, and a helper built without
  it (the portable release build) uses ffmpeg as before.
- Each new frame is sent as soon as it is ready instead of on the next tick of the frame clock
  (`USCREEN_WRITE_ON_FRESH=0` turns it off). Laptop-to-tablet lag went from about 75 ms to about
  30 ms, the frame rate from about 37 to 85-90 fps.
- The tablet's real refresh rates are read from Android on first connect (`max_refresh_hz` in its
  profile) and the frame rate is capped to them; the settings app only offers rates the tablet has.
- New command `uscreen tune` measures encoders and quality settings on the live stream and picks
  the one with the lowest lag at a full frame rate.
- `make update` builds and installs everything, restarts the service and waits until each tablet
  runs the matching app version. The settings app's Health page shows the daemon, settings app and
  tablet app versions.
- The tray menu has the three modes (Screen, Touchpad, Graphics tablet) as radio items and, in
  graphics tablet mode, a Pen submenu (Pen, Mouse, Dynamic), in place of one long "Graphics tablet
  mode (pen only, no second screen)" checkbox that could not choose Touchpad. A choice from the tray
  now acts on the connected tablet when it has its own saved mode.

Upstream fixes from UScreen 1.2.15 to 1.2.20, re-done for this tree (see
`experiments_and_findings/108_upstream_sync_1.2.20.md`):

- The tablet app's relaunch wait now really grows (5 s, 10 s, 20 s, ... 10 min)
  when the app keeps crashing right after it opens. Seeing it alive for a moment
  used to reset the wait, so a crashing app was reopened every few seconds.
- The `adb reverse` tunnels are put back by themselves when the adb server was
  killed or restarted while the tablet stayed plugged in; the stream used to stay
  stuck on "connecting" until a replug.
- `uscreen doctor` suggests the HEVC encoder of the GPU in use (hevc_vaapi on
  Intel/AMD, not always hevc_nvenc), only after a test frame encodes, and offers
  10-bit only where a Main10 test frame encodes. `uscreen check-encoder --ten-bit`
  checks the same. The stream log says when a 10-bit setting is ignored on
  hevc_vaapi (which stays 8-bit on purpose).
- The systemd unit no longer runs `uscreen stop` as `ExecStop`, which could stop
  a daemon that had just been started again by a restart.
- The update check, the tablet's "UScreen Pro is working" note, the GNOME
  extension, the packages and the release script point at
  github.com/harshp2008/UScreen-Pro instead of the upstream repository.

Internal (no change in behaviour; see `docs/cleanup/CHANGES.md`):

- The code that enables, places and removes the virtual output, and pins the input devices to it, is chosen by one function per
  session (`desktop::display::backend()`) instead of repeated `if` chains; KDE's part moved into `desktop/kde/`.
- Android classes moved into `com.uscreen.input` and `com.uscreen.video`; the desktop app's components into `wizard/`,
  `power/` and `shell/`.
- Every platform-specific place carries a `PLATFORM(<name>)` comment; `docs/architecture/` explains the design and how to add a
  desktop.
- CI checks formatting and the settings parity of the host, the tablet app and the desktop app.

Settings overhaul (desktop app and tablet app, kept in step; see
`experiments_and_findings/105_settings_overhaul.md`):

- Settings that do not touch the stream save by themselves a second after a
  change, with a "Saved" note and an Undo toast. Settings that restart the
  stream (encoder, frame rate, bitrate, quality, resolution, mode, ports) wait
  for an explicit Apply.
- Two touchpad styles: Clickpad (tap anywhere, a faint bottom-right corner
  for right click) and Classic buttons (a pad that only moves the pointer,
  Left and Right buttons below it, an optional Middle button, tap-to-click off
  by default).
- Touchpad feedback: a vibration with a Light / Medium / Strong strength, a
  click sound, and a button that lights up; left taps in native-gesture mode
  now tick too. The tablet app says when the device has no vibration motor.
- "Open app on connect" is Never (default), From home or lock screen, or Always.
  An update that replaces the tablet app while it is open reopens it afterwards,
  whatever that setting says.
- Idle dimming applies in Extended Display mode only, touches in the tablet
  app count as use, and the pointer position comes from the compositor on
  GNOME Wayland, so moving the mouse onto the tablet's screen wakes it.
- The dim and undim curves are edited by dragging two handles.
- The Stylus tab is grouped into Pen, Pen menu and Screen cards. The pen menu
  hold time is 0.5 to 1.5 s. The pen-cursor hide setting is removed.
- Pen side buttons can send undo, redo, copy, paste, cut or select all, or
  open the pen menu, as well as right click, middle click or nothing.
- A new Interface size setting for virtual displays: Automatic, or a custom
  scale from 50 % to 300 %. On GNOME Wayland the daemon sets it through
  Mutter's display service (the same call the Settings app makes), snaps it to
  a scale the display supports and moves the monitors to its right along. It
  applies as soon as the setting is saved, and the daemon puts it back within a
  few seconds if the desktop forgets it. The same setting works on Hyprland
  (`hyprctl`) and KDE Plasma (`kscreen-doctor`); those two are built and unit
  tested but not yet run on those desktops. X11 has no per-output scale.
- Settings that wait for Apply show a glowing dot beside their label.
- The tablet app confirms a setting that changed while it is running with a
  short "Settings updated" note.
- Rows wrap instead of clipping, columns follow the pane width, hints are
  shorter, durations are in seconds, and the mode tab names the pen style.

Onboarding warnings and a tidier stats overlay:

- The fps / bandwidth overlay and its switch exist in Extended Display mode only.
- The wizard marks Tailscale as experimental and has a Connection Failed? box
  that explains MAC randomization.

Ported from upstream UScreen 1.2.14 (backend only; see
`experiments_and_findings/60_cleansing_and_upstream_sync.md`):

- Less delay on the tablet, most of all when little on the screen is moving.
  ffmpeg now writes AVI, whose chunks state their size, so each frame leaves as
  soon as it is encoded instead of waiting for later frames to show where it
  ends.
- The virtual display's EDID now stores the physical size in the right bytes
  (they were swapped), so compositors see the tablet's real size.
- VAAPI is only given `-async_depth 1` when this ffmpeg lists the option.
- The video port asks for a keyframe only after the client has presented the
  session token.
- `adb reverse` also maps the app's fixed device ports (8890/8891) to each
  tablet's own host ports, so an app started by hand reaches its session.
- Cinnamon: pen and touch are mapped to the tablet's output through Cinnamon's
  own device settings as well, and an X11 session re-applies the mapping after
  RandR changes. Identical-EDID tablets on X11 no longer match each other's
  outputs.
- The EVDI helper steps down the capture pipe size when 1 MiB is refused.
- Android: a decoder that fails fatally is rebuilt at the next fallback tier
  instead of leaving the picture frozen; settings the host already accepted are
  not replayed on reconnect.
- Touchpad mode ([#40](https://github.com/majmichu1/UScreen/issues/40)): a
  switch in the tablet's settings makes fingers move the computer's pointer like
  a laptop touchpad. Tap clicks, tap and drag drags, two fingers scroll, a
  two-finger tap right-clicks, three fingers middle-click. The pen is not
  affected. The computer gets a plain mouse device ("UScreen Touchpad"), made
  the first time it is used.
- `uscreen check-encoder <name>` reports whether an encoder can encode a frame.
- `uscreen doctor` mentions NVIDIA next to VAAPI and no longer says KWin 6.8.2
  always crashes (patched builds exist).

## 1.2.12 — 2026-10-31

- On GNOME, Cinnamon, COSMIC, Hyprland and plain X11 sessions the daemon no
  longer looks for KWin or touches the on-screen keyboard setting, and no
  longer logs "Cannot reach KWin over D-Bus" at start, which read like a
  fault and was not one ([#41](https://github.com/majmichu1/UScreen/issues/41)).
  Plasma behaves as before.
- `uscreen doctor` warns when KDE's compositor is version 6.8.2, which crashes
  the whole desktop when a virtual display is shown
  ([KDE bug 527984](https://bugs.kde.org/show_bug.cgi?id=527984); fixed on the
  Plasma 6.8 branch on 29 October 2026, first seen on 6.8.2, 6.8.1 is fine),
  and [docs/faq.md](docs/faq.md) says what to do about it. Reports of a
  compositor that crashes the moment the tablet connects, such as
  [#37](https://github.com/majmichu1/UScreen/issues/37), match it.

## 1.2.11 — 2026-10-24

- The tablet app no longer overwrites `fps` and `bitrate` in `config.toml` every
  time it connects. Once you had pressed Apply in the app's ⚙, the app
  remembered "the user chose these" and re-sent its own copy on every
  connect, and the daemon wrote it into the config — undoing a value set in
  the file or the GUI ([#37](https://github.com/majmichu1/UScreen/issues/37)).
  Now the daemon tells the app its current fps and bitrate when it connects,
  and again whenever they change on the computer; the settings sheet shows
  those, and the app sends settings only when you press Apply. Needs the
  computer side and the app updated together: a new daemon with an old app
  still gets overwritten, and a new app with an old daemon keeps its own
  numbers. The daemon half was tested against a simulated app (greeting,
  Apply, no echo loop); the app half was compiled but not run on a tablet.

## 1.2.10 — 2026-10-18

- Pen: a touching pen never reports zero pressure. A very light tap can come
  from the tablet as exactly 0 (a Xiaomi Focus Pen Pro does), which says
  "touching" with the button and "not touching" with the pressure, and libinput
  then drops the tap. The pressure while the pen is down is now at least 1,
  hover and lift still send 0. This alone is not always enough — libinput's
  tip-down threshold is higher — so [docs/faq.md](docs/faq.md) has the
  libinput quirk that completed the fix for the reporter, to be added by hand
  for now ([#34](https://github.com/majmichu1/UScreen/issues/34)). The
  automatic install of that quirk is planned, after it has been checked
  against a live device.
- Graphics-tablet mode no longer leaves the same text on an OLED screen for
  hours. The explanation is shown for eight seconds and the screen then goes
  fully black — pen and touch keep working — with a new switch, *Black screen
  in graphics tablet mode*, in the app's ⚙ to turn that off
  ([#32](https://github.com/majmichu1/UScreen/discussions/32)).
- The capture helper's downscaling path (`stream_scale` 2 to 4) is 1.3 to 1.8
  times faster, with byte-for-byte the same output (checked against the old
  code on random frames of several sizes and every pixel layout). It was the
  expensive way to lighten the load on a slow machine: per pixel about four
  times the cost of converting at full size.
- VAAPI on a laptop with two GPUs: the daemon picks the first render node that
  really encodes a frame instead of always using `renderD128`, which is
  whichever driver loaded first — NVIDIA's when it won, and NVIDIA's VAAPI
  cannot encode, so Intel or AMD next to it went unused and the encoder fell
  back to the CPU. `vaapi_device` in the config chooses a node by hand, and
  `uscreen doctor` shows the one in use.

## 1.2.9 — 2026-10-10

- App: a still screen no longer makes the picture flash forever. After every
  reconnect the host sends the codec config and then waits for the next
  keyframe, which on a motionless desktop is twelve seconds away (a keyframe
  every 60 frames, and an idle screen sends five frames a second). The
  decoder watchdog counted its silence from the moment the decoder was
  created, so when the fourth frame finally arrived it looked as if the
  decoder had shown nothing for four seconds, restarted it, closed the socket,
  and the cycle began again. It now counts from the first frame the decoder was
  given ([#26](https://github.com/majmichu1/UScreen/issues/26)). Not seen on
  hardware yet; the reporter's logcat shows exactly this pattern.
- App: new *Touch input* switch in the settings sheet. Off sends only the pen
  and no fingers at all, for drawing with a resting hand; it applies at once
  and is remembered ([#30](https://github.com/majmichu1/UScreen/discussions/30)).
- Graphics-tablet mode on Plasma 6 picks the primary screen properly. Plasma 6
  replaced the `primary` flag with a `priority` (1 is primary), the daemon only
  looked for the flag, found none and took the first enabled output in the
  list — on a multi-monitor desktop not necessarily the screen in front of you.
- X11: the virtual output is recognised by its EDID instead of its name. Xorg
  does not call an EVDI output `DVI-I-1` as the kernel does but `DVI-I-1-1`,
  so the X11 support added in 1.2.8 would not have found it at all; matching
  on the EDID we wrote also stops a real monitor that happens to be called
  `DVI-I-1` from being mistaken for ours.
- App: *Rotate automatically* works on tablets whose natural orientation is
  landscape (many Lenovo, Fire and Wacom tablets). The sensor reports angles
  from the panel's natural upright, and the app assumed that was portrait, so
  on those tablets holding them normally asked for nothing and turning one to
  portrait flipped the picture upside down. Phones and portrait-natural
  tablets behave exactly as before.
- Pen: lifting the pen now sends its last position before the tool leaves
  proximity. The lift was one event frame that dropped the position and took
  the tool out at once, and libinput ignores axes in a frame that ends
  proximity, so every stroke stopped one sample short. The lift is now two
  frames, tip up and then proximity out, like the touch-down already was.
- Wireless debugging found by name (Android 11's `adb-…._adb-tls-connect._tcp`
  serials, which have no colon) is recognised as Wi-Fi instead of USB, in the
  daemon and in `uscreen doctor`.
- App: the app's data is no longer included in Android backups; it holds the
  session token the daemon hands the tablet.

## 1.2.8 — 2026-10-03

- App: the S Pen side button works while the pen hovers. Android reports it
  as a separate press event only sometimes, and never to the touch listener
  when the pen is in the air — which is when it is pressed to pan or
  right-click — so the button did nothing for anyone who pressed it before
  touching down. The app now reads the button from every pen event
  ([#23](https://github.com/majmichu1/UScreen/issues/23),
  [#25](https://github.com/majmichu1/UScreen/issues/25)).
- Pen and touch are mapped onto the tablet's screen on GNOME (Wayland) and on
  X11 sessions other than Plasma, which used to be manual everywhere but KDE
  and Hyprland ([#4](https://github.com/majmichu1/UScreen/issues/4)). On
  GNOME the daemon writes the per-device `output` setting that Settings →
  Wacom Tablet → Map to Monitor writes, with the monitor's identity taken from
  mutter itself; on X11 it runs `xinput map-to-output` and `xrandr` (the
  `xinput` package is needed). Neither is confirmed on real hardware yet — the
  log shows each step and `uscreen doctor` says which path is in use. Also,
  the daemon no longer spends three seconds waiting for `kscreen-doctor` on
  desktops that do not have it.
- Fix: red and blue swapped on the tablet (a blue desktop arriving orange).
  The capture helper read every framebuffer as B,G,R,x, but the compositor
  chooses the pixel format and can hand the virtual screen over as
  ABGR8888, which is R,G,B,x — seen in a COSMIC log, and a Rocky Linux user
  whose picture was fine until a reboot
  ([#29](https://github.com/majmichu1/UScreen/issues/29)). The helper now
  takes the channel order from the format libevdi reports, for all four
  32-bit RGB layouts, and logs when it is not the usual one. Checked against
  all four layouts with pure red, green and blue; not yet confirmed by the
  reporter, whose log line would settle it.
- COSMIC: if the virtual output is off, the daemon switches it on with
  `cosmic-randr` (it used to look for `kscreen-doctor` and wait three seconds
  for nothing). In [#26](https://github.com/majmichu1/UScreen/issues/26) the
  output turned out to be on already, so that report's flashing picture is a
  different problem and is still open. Pen and touch mapping stays manual on
  COSMIC. Not confirmed on a real COSMIC session; the log shows every
  `cosmic-randr` answer.
- App: the S Pen button is also recognised when a Samsung build reports it as
  a secondary mouse button rather than the stylus button.
- `uscreen doctor` flags Android's Night Light and Xiaomi's Reading mode, not
  only Samsung's blue light filter. They warm the picture too, and a schedule
  makes it look right in the afternoon and wrong in the evening.
- App: the settings sheet scrolls. On a short landscape screen, like a Fire 7's
  600 px, everything below the first few settings was out of reach
  ([#27](https://github.com/majmichu1/UScreen/issues/27)).
- `uscreen doctor` no longer reports a FAIL for KWin on desktops that are not
  Plasma; it says the mapping is manual there
  ([#26](https://github.com/majmichu1/UScreen/issues/26)).

## 1.2.7 — 2026-09-26

- App: a decoder that refuses its configuration steps down the same ladder as
  one that stalls (without the low-latency hints, then Android's software
  decoder) instead of being asked for the same thing every half second. The
  video connection only opens once a decoder exists, so that loop left the
  app on "Waiting for the host" while the host showed everything working —
  a Tab S10 FE+ at 90 fps, where the hints ask the decoder for an operating
  rate of 180 ([#10](https://github.com/majmichu1/UScreen/issues/10)). Each
  refused decoder is also released now; they used to pile up until the chip
  had none left.
- Arch: the PKGBUILD shipped with every release since 1.1.0 still said
  `pkgver=1.1.0`, so `makepkg` built the 1.1.0 source and failed at
  `package()`. The version is now set when the release is built, like the
  deb and rpm versions, and the release check refuses a stale one. The 1.2.6
  release file has been replaced with a corrected one
  ([#21](https://github.com/majmichu1/UScreen/issues/21)).
- Hyprland: the daemon switches the virtual output on itself. Hyprland listed
  it with the tablet's mode and left it at 0x0, so nothing was rendered and
  the tablet stayed black; the automation only knew `kscreen-doctor`. It now
  uses `hyprctl` — only when Hyprland left the output off, so a monitor rule
  of your own still wins — at whole-number scale, placed on the configured
  side, and pins the pen and touch devices to it
  ([#19](https://github.com/majmichu1/UScreen/issues/19)). Not yet confirmed
  on real hardware.
- Several tablets: starting one tablet's capture killed every other tablet's
  capture helper — it cleared stray helpers by process name, and all of them
  have the same name. It now only clears a stray writing its own FIFO. The
  doctor stopped flagging one helper per tablet as a fault
  ([#5](https://github.com/majmichu1/UScreen/issues/5)).
- The encoder check at start tries the configured encoder twice, three
  seconds apart, before replacing it — at login a hybrid laptop's discrete GPU
  can still be waking up, and the replacement is saved to the config. When it
  does replace it, the log and `uscreen doctor` now say what ffmpeg reported
  instead of only that it failed.
- Several tablets: a slot with no EVDI device of its own is now refused with a
  message saying what to set, instead of starting a session whose helper hunts
  for any free card — with several starting at once that could put two helpers
  on one card. Extra tablets also get their remembered panel applied and
  written back under their own serial, which until now only the first one did
  ([#5](https://github.com/majmichu1/UScreen/issues/5)).
- Each tablet is remembered by its serial. The panel it reported is written to
  a `[tablets.<serial>]` block in the config and used the next time that tablet
  is plugged in, so the display is built for it straight away instead of coming
  up as the previous tablet and being torn down and rebuilt a second later —
  one helper start instead of two here, and on a slow laptop that was most of
  the half-minute before the first picture
  ([#17](https://github.com/majmichu1/UScreen/issues/17)). The block also takes
  `fps`, `bitrate`, `quality`, `stream_scale` and `position` for a tablet that
  should differ from the global settings.
- App: palm rejection really works now. The tablet does not report a resting
  hand as `TOOL_TYPE_PALM` at all — it arrives as an ordinary finger, which is
  why the desktop scrolled and opened windows by itself while drawing. Fingers
  are now ignored while the pen is in play (half a second after its last
  movement), and anything a finger left pressed is lifted when the pen takes
  over, which is how graphics tablets have always behaved.
- The mouse cursor parked where the pen was lifted lands in the right place on
  multi-monitor desktops. The pen is a tablet tool, which KWin keeps inside the
  output it is assigned to; a plain absolute pointer is not, and KWin spreads it
  across the whole desktop whatever the assignment says, so the cursor appeared
  further left and lower the larger the rest of the desktop was. The daemon now
  converts the position itself ([#18](https://github.com/majmichu1/UScreen/issues/18)).

## 1.2.6 — 2026-09-19

- New setting `pointer_handoff` (GUI: *Leave the mouse cursor where the pen
  was lifted*). On, as before, the pen parks the desktop cursor where it was
  lifted; off, no "UScreen Pointer" device is created at all, so the pen and
  touch drive only the tablet's screen and the mouse stays where it was —
  no more dragging the cursor back from the tablet to carry on working
  ([#18](https://github.com/majmichu1/UScreen/issues/18)). The misplaced
  cursor on mixed-scale layouts reported there is not fixed yet; turning the
  handoff off avoids it.
- The daemon checks that the configured encoder can actually encode a frame
  before using it, and switches to the first one that can (NVENC, then VAAPI,
  then libx264), saving the choice. A fresh config said `h264_nvenc`, and on
  a machine without NVIDIA that meant ffmpeg dying on every start while the
  tablet showed a spinner forever
  ([#15](https://github.com/majmichu1/UScreen/issues/15)). `uscreen doctor`
  checks the same way instead of trusting `ffmpeg -encoders`, which lists
  what ffmpeg was built with rather than what works.
- GUI: the config path no longer draws on top of the status message
  ([#16](https://github.com/majmichu1/UScreen/issues/16)).

## 1.2.5 — 2026-09-17

- App: palm rejection works now. Android's hidden `TOOL_TYPE_PALM` is 5; the
  app compared against 6, so a resting palm was forwarded as a finger and
  scrolled or clicked things — since the feature was added. A finger that
  Android reclassifies as a palm mid-gesture is also lifted on the host
  rather than left pressed.
- Daemon: a second daemon started as plain `uscreen` (no subcommand) was not
  recognised as one and could run alongside the first, both fighting for the
  capture device.
- Helper: the BT.709 chroma coefficients summed to −1, so pure greys and
  white carried a one-step blue cast (Cb 127 instead of 128).
- Daemon: the generated EDID is written to a temporary name and renamed
  into place, so a crash mid-write can no longer leave a truncated file that
  every later start would use.
- App: the frame-arrival ring index wraps instead of overflowing after 2³¹
  frames (about 14 months of continuous use).

## 1.2.4 — 2026-09-17

- App: when the decoder keeps stalling it now steps down a ladder instead of
  restarting the same way forever — the hardware decoder, then the hardware
  decoder without low-latency hints, then Android's software decoder, two
  stalls per step. One rendered frame no longer counts as recovery, since a
  decoder that only ever produces keyframes shows exactly one frame per
  restart, which is what a Galaxy Tab S10 FE+ on Android 16 does with the
  1.2.3 watchdog: 1 fps, the picture blinking on and off
  ([#10](https://github.com/majmichu1/UScreen/issues/10)). The decoder's name
  and output format are logged, so the next `logcat` names the component.
- App: frame timestamps handed to the decoder advance by 10 ms per frame
  rather than 1 µs. The host's sequence number still rides in them for the
  latency loop; the difference is that a decoder which paces or drops frames
  by timestamp now sees plausible ones.
- GUI: the settings window scrolls. It was clipped at the window's height with
  no scrollbar and a dead wheel, so on a small or portrait screen the lower
  settings were unreachable ([#14](https://github.com/majmichu1/UScreen/issues/14)).
- Fix: saving settings from the GUI erased the address remembered by
  `uscreen wifi`, since the GUI rewrites the whole config file and did not
  know the field yet.

## 1.2.3 — 2026-09-15

- Fix: the virtual monitor no longer exists while no tablet is attached. The
  EVDI helper used to run from daemon start, so the desktop saw a connected
  (if disabled) monitor at every boot — and a KDE layout saved as "only the
  UScreen screen" came up with the real screens black and no tablet in sight.
  The helper now starts when a tablet becomes a screen and stops when it stops
  being one, so the monitor appears and disappears like a cable
  ([#12](https://github.com/majmichu1/UScreen/issues/12)).
- App: a decoder that keeps accepting frames but never shows any is now
  restarted after 1.5 s, and after a second stall restarted without the
  low-latency hints. A Galaxy Tab S10 FE+ on Android 16 rendered one frame and
  then nothing while the host kept sending; the old check only noticed a
  decoder that stopped *taking* frames
  ([#10](https://github.com/majmichu1/UScreen/issues/10)).
- Packaging: the `.deb` recommends `evdi-dkms` instead of depending on it, so
  a module that fails to build for an unusual kernel no longer leaves
  `uscreen` unconfigured with its udev rule and modprobe file missing;
  `docs/installation.md` explains building the upstream module on kernels
  newer than the distribution's `evdi-dkms` supports, and the helper's hint
  when no EVDI device appears no longer refers to a Makefile target that
  package installs do not have
  ([#13](https://github.com/majmichu1/UScreen/issues/13)).
- Fix: with two Android devices attached the daemon took whichever one adb
  listed first on every check, so any reshuffle of that list looked like a
  different tablet being plugged in — the port forwards moved, the stream on
  the real tablet froze on its last frame and the app went black when it
  reconnected. The daemon now stays with the device it is driving for as long
  as it is attached, and when it has to choose it prefers the one that has
  the UScreen app installed ([#10](https://github.com/majmichu1/UScreen/issues/10)).

## 1.2.2 — 2026-09-14

- Fix: the pen's tilt axes were the wrong way round — a pen leaning right
  reported as leaning towards the user and vice versa. Android measures the
  stylus direction clockwise from the top of the screen, and that was
  decomposed into x and y the other way round
  ([#11](https://github.com/majmichu1/UScreen/issues/11)).
- `uscreen doctor` tells two Android devices apart from one device reachable
  two ways, and names them with their model. The daemon drives the first and
  launches the app there, so a second device sitting next to it shows nothing
  — which is worth saying rather than reporting "reachable 2 ways".

## 1.2.1 — 2026-09-13

- `uscreen wifi` sets the tablet up for wireless use in one step — it switches
  its adb to the network, remembers the address and the daemon reconnects to
  it by itself whenever the cable is out, so the adb dance is not something to
  repeat by hand ([#8](https://github.com/majmichu1/UScreen/issues/8)).
  `uscreen wifi --off` forgets it. The video and input ports stay on loopback.
- Fix: on Debian- and Ubuntu-based Plasma systems the daemon never mapped the
  tablet's touch and pen onto the virtual display, so they drove the wrong
  screen — plain `qdbus` is Qt5's and is often not installed there, only
  `qdbus-qt6`. KWin is now reached through systemd's `busctl`, which every
  target distribution has, with the whole qdbus family as a fallback
  ([#9](https://github.com/majmichu1/UScreen/issues/9),
  [#10](https://github.com/majmichu1/UScreen/issues/10)). The same call path
  carries on-screen-keyboard suppression, which was silently off there too.
- `uscreen doctor` reports whether KWin can be reached at all, instead of
  leaving the Desktop section empty when it cannot.
- The settings window now identifies itself to the desktop as `uscreen`, the
  same name as its menu entry, so the KDE task bar shows the UScreen icon for
  it instead of a generic monitor.

## 1.2.0 — 2026-09-12

- Performance: ffmpeg was converting every frame through RGB on the CPU
  because the BT.709 tags were given as output options, which ffmpeg 7+
  reads as a request to convert. Tagging the input instead drops the
  encoder process from about four cores to under half a core at 60 fps and
  removes a needless colour round-trip.
- Capture: the helper asks the compositor for the next frame as soon as the
  previous one is copied out instead of waiting for the next period tick,
  and keeps the framebuffer on huge pages, which cuts the copy from about
  6.5 ms to 4.5 ms at 2960×1848. Under motion that is 58–63 frames/s where
  it was 52–57 (at a 90 fps target), and a 30 fps target no longer lands
  at 24. The 5-second stats line now also shows how long the compositor
  took to answer and how long the copy took, which is how this was found.
- Icons: the app, the menu entry, the settings window and the tray now share
  one UScreen icon (amber tablet and stylus on charcoal) instead of the stock
  Android tile and a generic display glyph; the tray shows a dimmed variant
  in graphics-tablet mode.
- `uscreen doctor` warns when Samsung's Motion smoothness is on Standard,
  which holds the panel at 60 Hz whatever the app asks for.
- App: *Rotate automatically* in the ⚙ sheet follows the tilt sensor between
  the two landscape directions, so the tablet can be held camera-down for
  drawing (requested in
  [discussion #7](https://github.com/majmichu1/UScreen/discussions/7)); with
  it off, *Camera up* / *Camera down* pin the direction. The app reads the
  sensor itself because the system's own sensor mode never flipped the
  reference tablet.
- Fix: after leaving graphics-tablet mode the pen and touch could stay mapped
  to the laptop screen. The daemon now waits for the virtual display to be
  enabled before mapping the input devices and verifies the mapping instead of
  assuming it ([#6](https://github.com/majmichu1/UScreen/issues/6)).

## 1.1.0 — 2026-08-31

- Security: session token between app and daemon; capture FIFO moved out of
  `/tmp` into the per-user runtime directory.
- Packages: `.deb`, `.rpm`, PKGBUILD archive and `SHA256SUMS` in every release;
  binaries built against Debian 12 glibc so they run on any current
  distribution.
- Several tablets at once (`max_tablets`), each as its own screen.
- Update checks in the app, the GUI and the tray (report only).
- udev rule for `/dev/uinput`, so input works outside Bazzite.
- Fixes: PID-file race between daemon restarts, `uscreen stop` matching
  unrelated processes, GUI tablet detection with two adb devices, PATH-free
  menu and tray launching, atomic config writes with change logging.
- Minimum Android is 8.1 (it always was, in practice).

## 1.0.2 — 2026-08-30

- openSUSE support; userspace and kernel-module installs split so one failing
  package does not take the rest down; PATH check.

## 1.0.1 — 2026-08-30

- Fixes for issue #2: correct package names on Arch (AUR), Debian and Fedora;
  the daemon explains a missing EVDI device instead of retrying forever.

## 1.0.0 — 2026-08-26

- Wi-Fi as a fallback transport with a low-latency Wi-Fi lock, system tray
  icon, virtual screen on any side of the desktop, HEVC and 10-bit encoding.

## 0.4.0 — 2026-08-26

- Graphics-tablet mode switchable from the tablet; capture helper no longer
  spins a core when the output is disabled.

## 0.3.0 — 2026-08-25

- `uscreen doctor`, end-to-end latency measurement, input mapped to the
  virtual display (issue #1), optional in-process encoder.
