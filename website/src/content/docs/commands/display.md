---
title: "uscreen display"
sidebar:
  order: 15
---

`uscreen display reset-primary` makes the laptop's own screen the main screen again, so the top bar and the dock are on it. If Super+P switched that screen off, it is switched back on, to the left of the other screens. GNOME on Wayland only. It works whether or not the daemon is running.

With `--if-tablet` it acts only when a UScreen screen is the main screen or the only screen that is on. The systemd service uses that form after the daemon stops or crashes, so a main screen you chose yourself (an external monitor) is left alone.

The daemon does the same by itself when a tablet disconnects, 3 seconds after it has gone, and when the daemon is stopped. The tray menu and the settings window have the same action as **Make laptop the main screen**.

The layout is applied as a temporary one: `~/.config/monitors.xml` is not written. A closed lid stays off.

The options are in the [CLI reference](/UScreen-Pro/reference/uscreen-display/).

## Sources

- `host/src/desktop/gnome/primary.rs`
- `host/src/daemon/main_screen.rs`
