# UX audit: tablet app, laptop settings and tray (25 Dec 2026)

A fresh, critical pass over what a user sees. No product code was changed. Run record:
[132](../experiments_and_findings/132_ux_audit_tablet_apps.md).

## What was looked at

| Surface | Build | How |
|---|---|---|
| Android app | the APK installed on the SM-X616B, `1.3.0-alpha.1+8f63253` | Copied into a throwaway emulator (Android 16, 2560x1600, density 340) with a stand-in computer that sends the real protocol and a still picture |
| Laptop settings window | `main` at `47014e9` | The Vite dev server with the mock backend, in headless Chrome, 1024x720 and 860x580 |
| Tray menu | `main` at `47014e9` | Read from `host/src/daemon/tray.rs`; not clicked |

The real tablet was in use as a second screen, so nothing was tapped, rotated or changed on it. Screenshots show
mock data only. Uncommitted work in the main checkout is not covered.

Open [PR 14](https://github.com/harshp2008/UScreen-Pro/pull/14) rearranges the settings window. Findings it
already fixes are listed [at the end](#already-fixed-by-open-pr-14) and are not counted.

## Counts

| Broken | Confusing | Ugly | Polish | Total |
|---|---|---|---|---|
| 5 | 11 | 4 | 5 | 25 |

## Top 3 fixes

1. Make the overlays readable on a light-theme tablet (B1). UI.
2. Move the gear off the remote screen's close button (B2). UI.
3. Stop dropping settings changed while disconnected (B4). Behaviour.

## Broken

### B1. With a light theme, most messages over the picture cannot be read

The theme follows the system by default. The overlays paint a fixed dark background but take their text colour from
the theme, so a light tablet gets dark text on black.

![Light theme: thanks card, paused, updating, touchpad](assets/ux-audit-2026-12-24-devices/light-theme-overlays.png)

| Where | Contrast (4.5:1 needed) |
|---|---|
| First-connection thanks card, title | 1.01:1 |
| "Connection Paused by Host", "Settings updating...", "Updating App..." | 1.18:1 |
| Stylus and touchpad screens, title / body | 1.22:1 / 2.25:1 |
| Stats pill | 2.15:1 |
| "Device Locked" pill (computed from the colours, not captured) | 2.15:1 |
| Waiting spinner (pale accent on pale surface) | 1.16:1 |

The same title in the dark theme is 16.30:1. Ratios are computed from the theme colours, composited over a dark
desktop. Files: `ui/ConnectionScreen.kt`, `ui/HostOverlays.kt`, `ui/ActiveScreens.kt`, `ui/Onboarding.kt`.

Fix: draw everything that sits on the picture or on black with the dark colour scheme, whatever the system theme
(or with `inverseSurface` / `inverseOnSurface`). Give the spinner `accentSoft` (the green), or use the M3
Expressive `LoadingIndicator`.

### B2. The gear sits on the remote window's close button

The gear is in the top right corner, where a maximised window has its close button. Tapping "close" opened the
tablet's settings instead. In the light theme the gear cannot be seen while streaming (left), so it looks like the
tap went wrong.

![Gear over the close button, and the settings that opened](assets/ux-audit-2026-12-24-devices/gear-over-close-button.png)

Fix: a small handle on the middle of a side edge, away from all four corners, with its own scrim so it is visible
on any picture. Letting the user drag it elsewhere is better still.

### B3. With only Wireless debugging on, the app says debugging is disabled

In `WaitingScreen` (`ui/Onboarding.kt`) the state is `DEBUGGING_DISABLED` when `!usbAdbOn`. `wifiAdbOn` is read
and never used. Someone who set up the wireless route is told to turn on what they do not need.

Found by reading the code. Trying it in the emulator cut the emulator's own debug link, so it is not confirmed on
screen.

Fix: require both to be off (`!usbAdbOn && !wifiAdbOn`), and add a test for the four combinations.

### B4. Settings changed while disconnected are silently lost

`sendSetting` (`input/TouchCapture.kt`) returns at once when not connected. The tablet shows the new value, never
sends it, and the computer's `config_update` on reconnect overwrites it. Found by reading the code.

Fix: keep unsent changes and send them on connect before applying the computer's settings. Simpler: disable the
synced rows while disconnected and say why.

### B5. "Copy IP" copies an address that was made up

With no Wi-Fi address, the button puts `192.168.1.1` (usually the router) on the clipboard and says it copied the
tablet's IP (`ui/PairingGuideScreen.kt`).

![The clipboard preview shows 192.168.1.1](assets/ux-audit-2026-12-24-devices/copy-ip.png)

Fix: disable the button and say "Not on Wi-Fi".

## Confusing

### C1. First run does not say what to do

A new user sees "UScreen", a spinner and "Waiting for UScreen desktop...". Nothing says a program is needed on the
computer, where to get it, or to plug in a cable.

![First run](assets/ux-audit-2026-12-24-devices/first-run.png)

Fix: three short steps under the spinner (install on the computer, plug in USB, allow debugging), with the download
address and a link to wireless pairing.

### C2. Two minutes pass before any help, and the help is jargon

Only after 120 seconds does "Host Offline" appear: "The UScreen Pro daemon is not running on your PC." A cable or
network fault gives the same text, so it can be wrong.

![Host Offline](assets/ux-audit-2026-12-24-devices/host-offline.png)

Fix: offer help after about 15 seconds. Say "Can't reach your computer", then list the causes: UScreen Pro not
open, cable, Wi-Fi. No "daemon", no "Host".

### C3. "Open Settings" does not open the part that helps

"Not connected. Please pair with your PC." has an "Open Settings" button. It opens Settings on "Display & Input";
pairing is two taps further, under "Connection".

Fix: open the pairing guide directly and name the button "Pair with your computer".

### C4. The pairing guide's step 3 is backwards

"Tap 'Pair device with pairing code' and enter the 6-digit code and the address shown in the UScreen app on the
computer." Android shows the code and address on the tablet, and they are typed into the computer.

Fix: "Tap 'Pair device with pairing code'. Type the code and address it shows into UScreen Pro on your computer."

### C5. The unpaired screen offers only "Uninstall App"

![Unpaired](assets/ux-audit-2026-12-24-devices/unpaired.png)

Fix: make "Pair again" the main action, add "Close", and keep "Uninstall" as a quiet text button.

### C6. The version warning covers the gear and shows build hashes

The red banner lies over the gear. Its text is 3.45:1 and its icon 1.30:1. It reads "Host: a1b913c, Device: ...".

![Version banner](assets/ux-audit-2026-12-24-devices/version-banner.png)

Fix: "Your computer and tablet have different versions. Update UScreen Pro on your computer." Put it at the bottom,
in `errorContainer` / `onErrorContainer`, with a way to dismiss it. Hashes belong in an About row.

### C7. The stats overlay hides the top left of the remote screen

It covers window controls and titles there, in the emulator and on the real tablet. Fix: move it to the bottom
edge, or let it be dragged.

### C8. Bitrate and frame rate need "Apply"; nothing else does

Every other control acts at once. Apply also closes Settings. Fix: apply these two when the finger lifts, and keep
Settings open.

### C9. In the settings window, "Apply" scrolls out of view

The button is at the top of the page and does not stick. Change an encoder setting lower down and Apply is above the
window (measured at y = -93 in a 720 px window). Only an amber dot marks the row, so it is easy to leave believing
the change is live.

![The amber dot is the only sign; Apply is off screen](assets/ux-audit-2026-12-24-devices/gui-apply-off-screen.png)

Fix: a sticky header, or a bottom bar "1 unapplied change · Apply · Discard" that names what is waiting.

### C10. "Click a grey value to override it" does not look clickable

Grey text reads as disabled. Choosing the same value as the global one also creates a pending override. Fix: a
"Change" button or a dropdown on each row, and treat an equal value as no override.

### C11. The wizard's wireless step warns of a failure that has not happened

A yellow "Connection Failed?" box shows before anything ran. The manual route says to "download and install the
UScreen APK manually" with no link or QR code.

![Wizard, step 4](assets/ux-audit-2026-12-24-devices/gui-wizard-wireless.png)

Fix: show the box only after a failure, and add the link and a QR code.

## Ugly

- **U1. Settings stretch across the whole tablet.** A label and its switch are about 1200 dp apart. Fix: a centred
  column of at most 640 dp, or two panes. ![Settings, Connection](assets/ux-audit-2026-12-24-devices/settings-connection.png)
- **U2. "Pen button" and "Second pen button" are two walls of ten chips.** Fix: one row each with a dropdown menu.
- **U3. The touchpad's button labels are barely there, even in the dark theme** ("Right click" is white at 25%).
  The instructions also sit on the pad. Fix: `onSurfaceVariant` labels, and hide the instructions after first use.
- **U4. The thanks card covers the picture, and its actions are bare text.** Fix: a snackbar at the bottom with a
  text button, or put it in Settings.

## Polish

- **P1.** The waiting screen says "UScreen"; the product is "UScreen Pro".
- **P2.** In switch rows only the switch can be tapped. Make the row toggleable, which also gives screen readers one
  control with a name (`ui/SettingsParts.kt`).
- **P3.** The Quality and Bitrate sliders on the Modes tab have no accessible name.
- **P4.** "Setup via USB" and "Setup Wireless Pairing" should read "Set up". "Preferred transport" could be "Connect
  using". The tray's "Stop Daemon (Quit)" could be "Quit UScreen Pro".
- **P5.** The app pins `material3:1.5.0-alpha04`; 1.5.0 is now stable on Google's Maven repository.

## Material 3 Expressive

The app uses `MaterialExpressiveTheme` with expressive motion and a green scheme. It departs in two places that
affect the fixes above: its own small corner radii (4 to 12 dp) and its own small type scale (10 to 14 sp), both set
to match the desktop window. A full component-by-component check is a separate queued item
(`m3-expressive-audit`) and was not repeated here.

## Seen while auditing, not a UI finding

The running daemon had 20 `adb connect` processes waiting at once, all to one saved tablet address that no longer
answers. It starts another about every 6 seconds and each one lasts more than 2 minutes. Fix: one attempt per
address at a time, with a timeout.

## Already fixed by open PR 14

- App locking: turn it off, leave the Advanced page, come back and turn it on, and the list is empty (read from the
  code on `main`; PR 14 keeps the list in `App.tsx`).
- "Show Settings" in the tray could not raise a window already open.

## Not checked

- On screen: immersive mode, the "Device Locked" pill, the Connect / Not now notification, the software-decoding
  note, screen readers, the tray menu.
- On the real tablet (it was in use): rotation while streaming, pulling the cable and reconnecting, S Pen hover and
  buttons, switching theme while streaming.
- On the phone (it is on the old laptop): the whole app at phone width, above all the chip rows and the settings.
