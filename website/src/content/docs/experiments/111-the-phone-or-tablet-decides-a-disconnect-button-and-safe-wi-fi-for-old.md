---
title: "111 The phone or tablet decides, a Disconnect button, and safe Wi-Fi for old devices"
sidebar:
  order: 72
  label: "111 The phone or tablet decides, a Disconnect button, and sa"
---

Date: 17 to 18 December 2026, 23:50 to 00:20 IST. Machine: Main laptop (HP Laptop 15, GNOME 46
Wayland). Branch `feat/seamless-handover`, not pushed. Built and unit-tested only: NOT installed, NOT
tried on a device yet (the tablet is in use by another task; the phone is unplugged by the owner).

| Field | Value |
| :-- | :-- |
| **ID** | 111 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | not recorded |

## What was tested

### What the owner asked (17 Dec, 23:58 to 00:03 IST)

1. The device must not connect silently. While it is used as a screen it should say so, with a
   notification that has a way to turn it off, and there must be a way to disconnect on the device.
   A prompt on the laptop is fine as an optional extra; the device side comes first.
2. Secure pairing. An open, unauthenticated adb port (5555) is dangerous for both the device and the
   computer.
3. Port 5555 is acceptable only for Android 10 and older, which have no paired wireless debugging.
   Detect the version automatically and warn once: "this is on you, not on us".
4. Several old devices at once must not clash on 5555.

### How pairing and connecting worked before this record (READ from the code, MEASURED on the devices)

- **USB:** the Android "Allow USB debugging?" prompt with the computer's RSA key.
- **Wi-Fi, Android 11 and newer:** paired, TLS-encrypted wireless debugging (record 109). No 5555:
  `ss` on the tablet (Android 16) and the phone showed no listener on 5555, and
  `service.adb.tcp.port` was 0.
- **Wi-Fi, Android 10 and older:** plain `adb tcpip`, only with `allow_legacy_fallback = true`
  (off by default).
- **The stream:** the laptop listens only on 127.0.0.1:8890 and 8891 and reaches the device through
  `adb reverse`. Each daemon run makes a new random token (32 bytes from /dev/urandom, file mode
  0600); video and input both check it (constant-time compare).

### Gaps found

1. **The device had no say.** Any device with a saved `[tablets.<serial>]` profile got a display
   started with no question, and with `auto_open_app = "idle"` the laptop ran `am start` whenever the
   device sat on its home or lock screen. That is what kept pulling the phone back on 17 Dec. The
   notification ("UScreen Active") had no Disconnect.
2. **The device ends of the `adb reverse` tunnels listen on all addresses.** From the laptop,
   192.0.2.10:8890 and 8891 on the tablet accepted a connection over the LAN. The token stops anyone
   from reading the screen or sending input, but a failed input login makes the laptop relaunch the
   app, so a stranger on the network can cause relaunches and log noise. NOT fixed yet (next step:
   tunnel to a local-only socket on the device).
3. **`uscreen wifi` fell back to 5555 when the Android version could not be read**
   (`unwrap_or(0) >= 30`).
4. **The legacy warning was only a log line.**
5. **`uscreen wifi` saved one global address,** so a second old device replaced the first one's.
6. **A saved address was trusted before the device's own serial.** If the router hands an old
   device's address to another device, the new one was taken for the old one, profile included.

Not UScreen, noted for the owner: on the laptop `whatsapp-bridge` listens on *:8080 and `fluidsynth`
on *:9800; the tablet has other apps on 0.0.0.0:8000 and 38233.


## Result

### What changed



### The device decides (host `net/consent.rs`, app `LinkConsent*.kt`)

Before starting a display, and before every `am start`, the laptop asks the device:
`adb shell am broadcast -n com.uscreen/.LinkConsentReceiver -a com.uscreen.LINK_QUERY --es host <name>`.
The receiver is guarded by the DUMP permission, which only adb's shell and the system hold, so other
apps can't ask or answer. The answer is one of:

| Answer | When | What the laptop does |
| :-- | :-- | :-- |
| `allow` | auto-connect on (default), or Connect tapped / app opened since the device last started | starts the display as before |
| `ask` | auto-connect off and nothing allowed yet | starts nothing; the device shows "Use as a second screen for <computer>?" with Connect and Not now |
| `stopped` | Disconnect tapped | starts nothing, opens nothing, and removes a running display within a few seconds |
| no answer | an app from before record 111 | behaves as before (so an older app keeps working) |

Example: auto-connect off, the tablet is plugged in. The laptop asks, gets `ask`, and does nothing.
The tablet shows the Connect notification. Tap Connect, and within about 5 s the laptop asks again,
gets `allow` and starts the display. Not now silences the prompt for an hour. The prompt repeats at
most every 10 minutes.

The answers are cached for 4 s on the laptop, so asking costs one adb call per device every few
seconds. Unpairing a device clears its cached answer.

The app refuses on its own side too: a launch that carries the laptop's ports or token is closed at
once unless the answer is `allow`. Opening UScreen by hand is always a yes and lifts a Disconnect.

### Notification and Disconnect (app)

- While in use, the notification reads "Second screen for <computer>" with a **Disconnect** button,
  shown on the lock screen too.
- Settings > Connection has an **Auto-connect** switch (on by default) and a **Disconnect** button.
  The switch is stored on the device only; the computer cannot change it.
- Disconnect closes the video and input links, stops the foreground service, closes the app and
  answers `stopped` until the app is opened by hand. The notification buttons go through a receiver
  that is not exported, so no other app and no adb command can press them.

### Old devices (Android 10 and older)

- `uscreen wifi` stops and changes nothing when the Android version can't be read. It never guesses.
- Every old device gets its own port, 5556, 5557 and so on (the same rule the daemon's automatic
  set-up already used), saved in its own `[tablets.<serial>]` section.
- The warning is shown once per device: printed by `uscreen wifi`, and as a desktop notification.
  It is remembered as `legacy_warning_shown = true` in that device's section.
- `uscreen wifi --off` with the device on the cable also forgets its own address and puts its adb
  back on USB (`adb usb`), which closes the port.
- Discovery asks the device for `ro.serialno` first and only then falls back to the saved address,
  and forgets an `ip:port` once it disappears from adb.

### Several devices at once (READ from the code)

Nothing on the laptop is fixed per device. Each connected device gets a slot `i` with its own ports
(video 8890 + 2i, input 8891 + 2i), its own EVDI virtual display, its own capture FIFO
(`capture-<i>.fifo`) and its own timing file (`/dev/shm/uscreen_timing_<i>`). On the device side each
device has its own IP address, so even two devices on 5555 would be two different `ip:5555` names;
the own-port rule above keeps their saved addresses apart as well.

### Tests (MEASURED, 18 Dec 00:15 IST)

- Host: `cargo test`: 254 passed, 0 failed, 2 ignored. New tests: `parses_each_answer`,
  `no_receiver_is_legacy`, `only_allow_and_legacy_permit`, `names_are_shell_safe`,
  `each_old_device_gets_its_own_port`, `legacy_warning_is_shown_once_per_device`. No compiler warnings.
- App: `./gradlew assembleDebug testDebugUnitTest`: builds; 64 unit tests, 0 failures, 0 skipped.
  Debug APK sha256 `a35e518bab6a549bd1ccd705e8868ed8d4648c37faeecc3c63cff8a5ef2f2dd6`.
- NOT yet tested on a device. To test on the tablet, once it is free: install host and app as a
  matching pair, then check (1) auto-connect on: plugging in starts the display as before;
  (2) Disconnect in the notification: display gone within 5 s, no relaunch for 5 minutes;
  (3) open the app by hand: display comes back; (4) auto-connect off: plug in, Connect notification,
  nothing starts until Connect.

### Known limits

- With an older laptop daemon (before record 111) the app still refuses launches after Disconnect,
  but the old daemon keeps trying to open it, so the app may flash open and shut. Use a matching pair.
- An app from before record 111 answers nothing, and the laptop then behaves as before.
- Gap 2 (device-side tunnel ends reachable on the LAN) is still open.
- No old (Android 10 or older) device was available, so the legacy path is tested by unit tests only.

### Undo

All of it is in one commit on `feat/seamless-handover` ("feat: device decides, Disconnect, safe
Wi-Fi for old devices"); `git revert <that commit>` undoes it. Without a revert:

- Turn the device prompt off: leave Auto-connect on (the default). A Disconnect is undone by opening
  UScreen on the device.
- Clear the one-time warning so it shows again: delete `legacy_warning_shown = true` from the
  device's section in `~/.config/uscreen/config.toml`.
- Go back to the app from before: install the earlier APK (backups in
  `~/.local/share/uscreen-backups/`). The laptop then treats the device as before record 111.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/111_device_consent_and_old_devices.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/111_device_consent_and_old_devices.md)
