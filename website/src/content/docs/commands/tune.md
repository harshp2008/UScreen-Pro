---
title: "uscreen tune"
sidebar:
  order: 14
---

`uscreen tune` finds the encoder settings that give the connected tablet the lowest lag at a full
frame rate, by measuring them on the real stream. It needs the daemon running and a tablet streaming
in Screen mode.

What it does, in order:

1. Saves the tablet's profile to `~/.local/share/uscreen/tune-backup-SERIAL.toml`.
2. Plays a full-screen moving test picture (mpv `testsrc2`) on the tablet's screen (`--screen`,
   `DVI-I-1` by default), so every frame changes. `--no-content` skips it.
3. Measures the current settings once as a warm-up, then each candidate: the encoders this computer
   has (VAAPI H.264 and HEVC, NVENC with an NVIDIA card, 10-bit only where a test frame really
   encodes in 10-bit, software x264 only with `--software`), then quality 18, 21, 24 and 27, then the
   bitrate ceiling (skipped for h264_vaapi, which runs at constant quality).
4. For each setting it restarts the tablet's stream, waits until frames arrive again (about 8 s, up
   to 25 s), waits 2 s more, then reads the daemon's own frame rate and true end-to-end lag for
   `--secs` seconds (8 by default).
5. Picks the winner: of the settings that held 90 % of the target frame rate (or 95 % of the best
   any setting reached, when none reached the target), the one with the lowest lag; within 2 ms the
   sharper (lower) quality number wins.
6. Puts the original profile back, also on Ctrl+C and on any error, unless `--apply` was given, in
   which case the winner is kept.

Example on a Samsung SM-X616B over Wi-Fi, 17 December 2026 (record 107): h264_vaapi quality 18 won
at 85 fps and 28 ms; HEVC reached 90 fps but at 65 ms.

The options are in the [CLI reference](/UScreen-Pro/reference/).

## Sources

- `host/src/cli/tune.rs`
- Record 107, round 5
