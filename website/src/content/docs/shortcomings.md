---
title: "Known shortcomings"
---

Problems and gaps that are known and not fixed. Each is a fact from the code or the records, not a guess.

### 1.3.0-alpha.1 is an alpha

It is the first public release. Expect rough edges, and report them on the
[issue tracker](https://github.com/harshp2008/UScreen-Pro/issues).

### Only one setup has been run

Ubuntu 24.04 with GNOME 46 on Wayland, with a Samsung Galaxy Tab S9 FE+ over USB. Every other desktop, distribution and tablet is untested here.

### The pen is experimental

Clicks, drags and pressure were checked with injected input, and pressure in Krita on an earlier build. Varying pressure, tilt, hover and palm rejection were not re-checked on this release.

### A very busy laptop can take the tablet's screen away

If the desktop does not answer three checks in a row, UScreen removes the tablet's screen so it cannot freeze the desktop. If the daemon is restarted after that it stays in safe mode, with no picture, until you run `uscreen reset-guard` and restart it. This happened twice during testing, once during a heavy compile (experiment 129).

### After a fallback to software decoding the tablet stays on it

If the tablet's hardware decoder fails and the app falls back to decoding on its CPU, it does not return by itself (about 30 frames a second). Close and reopen the app.

### The tablet app uses more CPU than the original UScreen's

About 120 % of one core against 80 % while a window moves, probably because of the sharpening filter, which can be turned off in the app's settings (experiment 129).

### The Dynamic pen style is experimental and GNOME-only

It needs the GNOME Shell extension to know which app has focus. Without it the pen stays on one route; `uscreen toggle-tablet` flips it by hand.

### A changed Shell extension needs a log out on Wayland

GNOME Shell on Wayland loads a new or changed extension only at login. The installer says so in its result line. The extension cannot be tested in a running session without logging out, so its changes are checked only for syntax and for agreement of the version lists.

### A resting real pen may not park

The pen is parked after 300 ms inside 1.5 mm. Only a 1 pixel injected rest was measured; a real S Pen's resting noise is unknown, and the radii are not yet settings.

### Android does not report pen hover distance

So the distance is not used by the hover filter.

### Wi-Fi has more stutter than the cable

The tail latency is worse on Wi-Fi; see the benchmarks.

### Package files were not run

The `.deb`, `.rpm` and Arch files exist in `packaging/`; this project did not build or install them.

## Sources

- `docs/backlog.md`, `docs/benchmarks.md`
- `experiments_and_findings/100_hover_park_and_recorder.md` ("Not verified")
- `extensions/uscreen-app-lock/metadata.json`, `compat/versions.js`
- `host/src/daemon/update.rs`
