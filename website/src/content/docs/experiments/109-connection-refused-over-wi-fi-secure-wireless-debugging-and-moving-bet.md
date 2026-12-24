---
title: "109 \"Connection refused\" over Wi-Fi, secure wireless debugging, and moving between USB and..."
sidebar:
  order: 70
  label: "109 \"Connection refused\" over Wi-Fi, secure wireless debuggi"
---

**Date**: 2026-12-17, 21:15 to 22:00 IST
**Branch**: `feat/seamless-handover` (off `exp/zero-copy-encode`), commits 04cf148, 70c4672, 518a327. Not pushed.
**Devices**: tablet SM-X616B `DEVICE_SERIAL` (Android 16, API 36) on "Patel Wifi" at 192.0.2.10; phone SM-A556E `DEVICE_SERIAL` at 192.0.2.11; laptop 192.0.2.12, Debian adb 34.0.4.
**Build installed**: 70c4672 (daemon, desktop app, tablet app), `make update` at 21:54 IST. 518a327 is built and tested but not installed yet.
**Verdict**: Wi-Fi failed because UScreen never made a Wi-Fi adb link, so the tablet had no tunnel to dial. UScreen now finds Android's encrypted wireless-debugging port by itself and never opens the plain port 5555 on Android 11 and newer. Unplugging USB moves the stream to Wi-Fi, and plugging it back moves it to USB, with about 1.3 s without a picture.
**Status**: running on Harsh's laptop and tablet as a test build.

| Field | Value |
| :-- | :-- |
| **ID** | 109 |
| **Date** | 2026-12-17 (as written in the file) |
| **Build** | `04cf148`, `70c4672`, `518a327` (as written in the file) |
| **Verdict** | Wi-Fi failed because UScreen never made a Wi-Fi adb link, so the tablet had no tunnel to dial. |
| **Raw results** | not recorded |

## What was tested

### The problem in plain words

The tablet app always dials `127.0.0.1:8890` (video) and `8891` (input) on the tablet itself. Those ports only exist while the laptop has an `adb reverse` tunnel open to that tablet. "Connection refused. Is UScreen running on your PC?" means exactly one thing: there is no tunnel on that tablet right now.

Example: Harsh pulls the cable. Over USB the tunnel lived on the USB adb link, and that link is gone. For a tunnel over Wi-Fi the laptop needs a second adb link over Wi-Fi. UScreen never had one, so the app kept dialling a port that didn't exist and showed the message.

### Why there was no Wi-Fi link

1. UScreen looked for the tablet's wireless-debugging port with `adb mdns services`. On Debian's adb 34.0.4 that command finds nothing: `adb mdns check` and `adb mdns services` are both empty, while a raw mDNS query from Python got answers from the tablet (192.0.2.10) and the phone (192.0.2.11). So adb's own mDNS code is the broken part, not the network.
2. The fallback read `getprop service.adb.tls.port`. Android 16 refuses that property to the shell ("Access denied finding property"), so it always read empty. An earlier note in this investigation took that to mean wireless debugging was off. That was wrong: after `adb_wifi_enabled` was switched 0 → 1, logcat showed "adbwifi started on port 37129", and `adb connect 192.0.2.10:37129` worked with no pairing, because the laptop's key `user@user` was already trusted.
3. The desktop app's "Setup via USB" fell back to `adb tcpip 5555` when mDNS found nothing. That is plain, unencrypted adb on every network the tablet joins.


## Result

### What changed



### UScreen finds the encrypted wireless-debugging port itself (no port 5555)

On Android 11 and newer, the daemon (`host/src/net/pairing.rs`), the `uscreen wifi` command (`host/src/net/adb/wifi.rs`) and the desktop app's "Setup via USB" (`uscreen-pro-gui/src-tauri/src/pairing.rs`) now:

1. switch wireless debugging on over USB (`settings put global adb_wifi_enabled 1`);
2. ask mDNS for `_adb-tls-connect._tcp` with UScreen's own small mDNS client (`host/src/net/mdns.rs`). It reads the answer packet itself, so the broken adb mDNS doesn't matter;
3. while the cable is in, also read adbd's listening ports from `/proc/net/tcp6` and `/proc/net/tcp`. Those are sockets of uid 2000 on every address. Android 16 hides the port property but not this table. The plain tcpip port and the `adb reverse` tunnel ports (8890, 8891), which adbd also owns, are left out;
4. try each port and keep the one where `adb connect` says "connected to". It is saved as the tablet's `wifi_address` and `secure_port` in `~/.config/uscreen/config.toml`.

No `adb tcpip` is ever run on Android 11 and newer. Android 10 and older have no wireless debugging and still use the old plain port. The app now says that this older kind is not encrypted.

The tablet's answer carried two instances, a stale one on 36411 and the live one on 37129. So every candidate is tried, not just the first.

### A saved address that stops answering is looked up again (no cable needed)

The wireless-debugging port changes whenever the tablet's Wi-Fi reconnects or adbd restarts. Every 6 s the watchdog already redials saved addresses. Now, when a saved device isn't attached, it also asks mDNS for its current port, at most every 30 s, and saves the new one.

Seen live at 21:56:57 IST: the phone's port moved from 33969 to 34613. The daemon found it over mDNS and reconnected within about 10 s of it going offline.

### Seamless handover between USB and Wi-Fi (on by default)

New setting `seamless_handover` (default `true`) in config.toml.

- While the tablet is on USB, the daemon keeps the Wi-Fi link (from section 1) ready as a standby, checking every 30 s.
- When the USB link goes away, the existing handoff moves the tunnels to the Wi-Fi link. That path already worked once a Wi-Fi link existed (about 1 s gap in the first test).
- When USB comes back, the tunnels move to USB. The old video and input sockets came over the Wi-Fi tunnel and would keep using it, so they are now closed on purpose (`host/src/net/handover.rs`, `move_clients`). The app reconnects on its own, through the new tunnel.

### Clearer messages in the tablet app

- The "refused" banner shows only after more than 4 s, so a normal reconnect doesn't flash it.
- With USB plugged in: "Plugged in, but your PC hasn't opened the link yet. Check that UScreen is running there and USB debugging is allowed."
- Without USB: "No link to your PC over Wi-Fi yet. Check that Wireless debugging is on and allowed for this network, and that UScreen is running on your PC. Plugging in USB once sets it up by itself."
- The pairing guide now explains wireless debugging: allow the network once, plug in USB once (easiest), or pair with a code.

### Measurements

| What | Result |
|---|---|
| `cargo test -p uscreen` (after all changes) | 248 passed, 0 failed, 2 ignored |
| Desktop app `cargo test` | 13 passed, 0 failed |
| Install, 21:54:31 IST | the daemon found 192.0.2.10:37129 (TLS) by itself 2.1 s after start |
| `adb -s DEVICE_SERIAL usb`, 21:55:33 | port 5555 closed (connect refused); adbd restarted, TLS port moved to 35049, the daemon was back on it within 8 s |
| USB drop (`adb reconnect`), 21:56:45 | USB → Wi-Fi at .197, Wi-Fi → USB at .525, old clients closed at .897, video client back at 46.506: about **1.3 s** without a picture |
| Encode to display over USB after install | p50 21.2 ms, p95 29.7 ms (417 samples) |

### Battery on the tablet (from Android's charge counter, screen on, streaming)

| Period (IST) | Link | Drain |
|---|---|---|
| 20:55 to 21:10 | Wi-Fi only | 302,700 µAh in 15.5 min, about **1.17 A** |
| 21:16 to 21:52 | USB (Wi-Fi joined, and from about 21:20 the encrypted standby link open) | 605,400 µAh in 36 min, about **1.01 A** |

The laptop's USB port does **not charge** this tablet. Android reports "USB powered: false", and the battery kept falling at about 1 A with the cable in. So USB saves about 15% (about 160 mA) against Wi-Fi only because Wi-Fi streaming keeps the radio busy, not because the tablet charges. At about 1 A, the tablet's battery lasts about 5 to 6 hours of streaming either way.

I didn't measure the standby link alone. It sends only TCP keepalives over a Wi-Fi connection the tablet keeps for the internet anyway, so I expect its cost to be too small to see against 1 A. The screen and content were not controlled, so treat these numbers as rough.

### Findings that are not fixed here

- **Tunnel ports reachable from the home network.** adbd opens the tablet's side of `adb reverse` on every address: `192.0.2.10:8890` and `:8891` accepted a TCP connection from the laptop over Wi-Fi. Anyone on the same Wi-Fi can reach them. Both servers require the session token (`require_token = true` in his config), so a stranger gets nothing. With `require_token = false` it would be an open view of the screen and an input channel.
- **The phone joined as a second display.** After the install, the daemon's watchdog reconnected the phone's saved address. The phone's UScreen app answered, so it became display 2 (EVDI card2) on the laptop. That is the existing auto-join for saved devices; it only worked now because the saved address was valid. If that isn't wanted, the phone's saved `wifi_address` can be cleared.
- **QR and code pairing in the desktop app** still find the pairing port through `adb mdns services`, which finds nothing on this adb. They should move to UScreen's own mDNS client. Typing `ip:port` by hand still works.
- **The desktop app's Tailscale path** runs `adb tcpip 5555`. Section "Tailscale" below.

### Using USB and Wi-Fi at the same time (research only)

The stream is one ordered sequence of frames. Splitting it across two links with different delays makes frames arrive out of order. The tablet would have to wait for the slower link (Wi-Fi, here about 5 ms on the wire with more jitter), so the result is the Wi-Fi latency, not better. USB is already far from full: about 0.5 Mbit/s for a still desktop and a few Mbit/s while moving, against about 40 MB/s that adb over USB 2 carries.

What does help is what section 3 builds: one link carries the stream, and the other stands by for a switch in about 1 s. A later idea worth testing: send input (touch, pen, about 1 kB/s) over both links and keep whichever copy arrives first. That could hide a Wi-Fi hiccup for input without touching video. Not built.

### Tailscale and Shizuku (research only, nothing built)



### How UScreen's Tailscale path works today

`pair_via_tailscale` in the desktop app needs the Tailscale app on the tablet. Over USB it runs `adb tcpip 5555`, then `adb connect <tablet tailnet IP>:5555`. The traffic inside the tailnet is encrypted by WireGuard, but port 5555 is plain adb on **every** network the tablet joins, the home Wi-Fi included, until adbd restarts. It has never been tried on his devices.

There is a second limit. Android's wireless debugging runs only while the tablet is on a Wi-Fi network it was allowed on, and never on mobile data. So adb over Tailscale can't work from anywhere, only from Wi-Fi networks.

### What clipsync-lab does

- **Built-in Tailscale** (`feat/embedded-tailscale`, unmerged). Tailscale's `tsnet` library runs inside the app's own process (Go, bound with gomobile). It uses no VPN slot, so the Tailscale app isn't needed. It forwards a `127.0.0.1` port to the hub's tailnet address. Measured there: APK +19 MB (arm64 only), memory +32 to 38 MB, cold start about 1.1 s. Sign-in is a browser page once, and the node key lives in app-private storage. The node `clipsync-sm-x616b` is online in his tailnet now.
- **Its own Shizuku-like helper** (`docs/design/embedded-helper.md`). The app pairs with its own adbd over wireless debugging and starts a small helper as the shell user. That gives clipboard access in the background. What makes it survive a reboot is the `WRITE_SECURE_SETTINGS` permission, granted once with `pm grant`. Android keeps wireless debugging on across a reboot only if Wi-Fi is up when boot finishes, so after boot the app switches wireless debugging back on itself.

### What UScreen needs

- **Shizuku: not needed.** UScreen needs no shell-user powers on the tablet; the laptop already does everything over adb. The only piece worth copying is `WRITE_SECURE_SETTINGS`, so the tablet app can turn wireless debugging back on after a reboot or a Wi-Fi change. That closes the "rebooted, no cable, connection refused" case.
- **Built-in Tailscale: possible, two ways.**
  - (a) Keep adb. The built-in node listens on one fixed tailnet port and forwards it to the tablet's own wireless-debugging port, found with Android's `NsdManager` the way clipsync does. The laptop runs `adb connect <tailnet IP>:<fixed port>`: encrypted adb inside WireGuard, with no port 5555 anywhere. The daemon doesn't change. It still only works while the tablet is on an allowed Wi-Fi.
  - (b) Skip adb for the stream. The built-in node forwards the app's `127.0.0.1:8890/8891` to the laptop's tailnet address. The daemon listens on its tailnet address only, and the session token still applies. This works on any network, mobile data included. It needs a new path in the daemon for sessions without adb, for settings, starting the app and screen size. That is a real design change.

### Recommended plan (each step waits for Harsh's go)

1. Grant `WRITE_SECURE_SETTINGS` to the UScreen app once over USB. The app then turns wireless debugging back on at boot and when Wi-Fi connects. Small change, Android side only.
2. Replace the Tailscale path's `adb tcpip 5555` with the encrypted wireless-debugging port over the Tailscale app. That works today and opens no plain port.
3. Move the desktop app's QR and code pairing to UScreen's own mDNS client.
4. Only if remote use away from home matters: built-in Tailscale, way (a) first, then (b). Latency should be close to Wi-Fi on a direct path; a relayed (DERP) path would be too slow for video. Measure both before building more.

### How to undo

- **Switch handover off and keep the rest:** set `seamless_handover = false` in `~/.config/uscreen/config.toml`, then `systemctl --user restart uscreen`.
- **Whole change:** reinstall the previous binaries from `~/.local/share/uscreen-backups/before-handover-2131/` (uscreen, uscreen-pro-gui, uscreen-menu, evdi_helper, app-debug.apk, config.toml), or check out `exp/zero-copy-encode` (1a20b3a) and run `make update`.
- **Port 5555 on the tablet:** `adb -s <serial> usb` closes it. It was briefly on during this investigation (an early test ran `adb tcpip 5555`) and was closed at 21:55 IST. Plain adb still needs the laptop's trusted key, but it isn't encrypted.
- **Wireless debugging itself:** Settings → Developer options → Wireless debugging → off.

### Sources

- clipsync-lab: `docs/design/embedded-tailscale.md`, `docs/experiments/2026-12-08-embedded-tailscale.md`, `docs/design/embedded-helper.md`.
- Tablet logs: `logcat -s adbd AdbDebuggingManager`, `/proc/net/tcp6`, `dumpsys battery`, `logcat -b events` battery broadcasts.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/109_secure_wifi_and_seamless_handover.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/109_secure_wifi_and_seamless_handover.md)
