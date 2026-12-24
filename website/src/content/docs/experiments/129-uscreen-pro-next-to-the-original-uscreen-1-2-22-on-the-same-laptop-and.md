---
title: "129 UScreen Pro next to the original UScreen 1.2.22, on the same laptop and tablet"
sidebar:
  order: 89
  label: "129 UScreen Pro next to the original UScreen 1.2.22, on the "
---

**Date**: 2026-12-25, 00:47 to 03:00 IST
**Branch**: `alpha/batch2`
**Build**: UScreen Pro c615540 (1.3.0-alpha.1); the original is the released `uscreen-1.2.22-x86_64-linux.tar.gz` and its `uscreen.apk` from `majmichu1/UScreen` (checksums matched)
**Verdict**: Pro puts more frames on the tablet (above all on a still screen), moves the cursor more smoothly and shows a picture sooner after a reconnect. It uses about 50% more CPU on the tablet, and its median latency was 1.7 ms higher.

| Field | Value |
| :-- | :-- |
| **ID** | 129 |
| **Date** | 2026-12-25 (as written in the file) |
| **Build** | `c615540`, `686a829` (as written in the file) |
| **Verdict** | Pro puts more frames on the tablet (above all on a still screen), moves the cursor more smoothly and shows a picture sooner after a reconnect. |
| **Raw results** | Kept in the repository under `experiments_and_findings/129_tools/`; not published. |

## What was tested

Machine: Main laptop (HP, Intel Core Ultra 7 155H, 22 GB RAM, Intel Arc Graphics, Ubuntu 24.04, GNOME Shell 46.0 on Wayland). Tablet: Samsung Galaxy Tab S9 FE+ (SM-X616B), USB.

```text
$ uname -a
Linux user 7.0.0-56-generic #56~24.04.1-Ubuntu SMP PREEMPT_DYNAMIC Thu Dec 10 13:49:54 UTC 2 x86_64 x86_64 x86_64 GNU/Linux
$ lscpu | head
Architecture: x86_64; CPU(s): 22; Vendor ID: GenuineIntel; Model name: Intel(R) Core(TM) Ultra 7 155H
$ free -h
Mem: 22Gi total, 15Gi used, 7.4Gi available; Swap: 8.0Gi, 7.7Gi used
$ lspci | grep -i vga
00:02.0 VGA compatible controller: Intel Corporation Meteor Lake-P [Intel Arc Graphics] (rev 08)
```

Load: 1.4 to 5.8 in the run the table comes from, with 19 to 20 `claude` processes open. The build of another run pushed it to 17 during the second attempt (below).

### How it was measured

`129_tools/side_by_side.sh`: both builds take turns, three runs each, with the same settings (1472x920 at 90, H.264 through VAAPI, "performance" power profile). The original ran from its unpacked folder with a throwaway `HOME` holding a copy of the settings, so nothing of it was installed on the laptop. Its tablet app was installed as `com.uscreen` and removed afterwards. `testcard.py` covers the tablet's screen, so none of the desktop is measured or recorded.

- **Frames a second**: frames the tablet's video surface presented (`dumpsys SurfaceFlinger --timestats`), with a still card and with a window-sized block moving on it.
- **Cursor**: distinct pictures a second in a screen recording on the tablet while the pointer circles.
- **Latency**: each daemon's own report during that circling, from encoding to the tablet saying the frame is on screen. Both apps send that from Android's frame-rendered callback.
- **CPU and GPU**: everything in the daemon's service, and the tablet app, while the block moves.
- **Reconnect**: from restarting USB debugging on the tablet (the cable being replugged, as far as the programs can tell) to the first video frame.


## Result

### Results (median of three runs)

| | Original 1.2.22 | UScreen Pro |
| :--- | :-: | :-: |
| Frames a second, still screen (of 90) | 4.8 | **65.6** |
| Frames a second, window moving (of 90) | 73.3 | **78.1** |
| Cursor pictures a second | 59.1 | **68.9** |
| Latency, p50 | **15.0 ms** | 16.7 ms |
| Latency, p95 | **21.8 ms** | 22.1 ms |
| Laptop CPU (% of one core) | **64.0** | 66.1 |
| Laptop GPU engine time | **22.0%** | 22.4% |
| Tablet app CPU (% of one core) | **80.2** | 122.4 |
| Picture after a reconnect, still screen | none within 30 s | **3.6 s** |

- **The still screen is a choice, not only a gain.** The original sends nothing much when nothing changes, which costs less power. Pro sends a frame on every tick in Max Performance Mode (the "performance" power profile), and about 30 a second otherwise.
- **Tablet CPU.** A sample of the app's threads shows `uscreen-sharpen` and the graphics driver's compute thread near the top in Pro and no counterpart in the original: the sharpening of a picture smaller than the screen (record 119, on by default, "Sharpen lower-resolution picture" in Settings). That it explains all of the difference was **not** tested by switching it off.
- **Reconnect.** The original's app connects and gets the decoder setup, but with a still screen it showed nothing in 30 s. It probably waits for the next keyframe; Pro's daemon asks for one when a viewer attaches.

### Reconnect, all runs

The first run measured only a still screen. The script then measured a moving pointer too, in runs taken while the laptop was loaded.

| Seconds to a picture | Original | Pro |
| :--- | :--- | :--- |
| Still screen | none, none, none (first run); 16.0, 4.9, 31.9, none | 3.7, 3.6, 3.5 (first run); 2.8, 2.2 |
| Pointer moving | 4.5, 3.6, 4.9, 3.4 | 4.2, 2.7 |

With something moving, the two are alike.

### Not clean: the second and third attempts

Their frame rates are **not used** above: other work shared the laptop (load 3 to 17), and the original's moving-window figure fell to 27 in one run. Twice the run stopped early because UScreen Pro's safety guard removed the tablet's screen:

- 02:35:53: load 17 from another run's compile.
- 02:53:55: load about 4, swap full, and another run's headless GNOME session using the same GPU.

Both times the desktop did not answer three checks in a row, **just after the original's daemon had stopped and Pro's had started and created its screen**. The guard did what it is for: it removed the screen, and after the script restarted the daemon it stayed off ("safe mode") until `uscreen reset-guard`, which was run both times. The tablet was checked afterwards: screen up, 60 frames a second, guard `healthy`.

**Cause not established.** The journal since 18 December has three earlier trips, all on 18 December. A user does not normally replace one daemon with another within seconds, but a desktop that stops answering for half a minute is serious enough to look at. Raw output: `129_tools/results/`.

### What changed

Only measuring tools (`129_tools/`). No change to UScreen. On the tablet, the old `com.uscreen` app (build 686a829) is gone, as approved; its APK is in `~/.local/share/uscreen-backups/before-alpha2-20261224/com.uscreen-on-tablet.apk` (`adb install` puts it back).

### Found, not changed

- The desktop stalls above.
- After a safety trip, a restart of the daemon stays in safe mode until `uscreen reset-guard`; the person sees a tablet without a picture.
- Pro's tablet CPU cost, probably sharpening.

### Sources

- `experiments_and_findings/129_tools/side_by_side.sh`, `testcard.py`, `results/`
- <https://github.com/majmichu1/UScreen/releases/tag/v1.2.22>
- Records 107 (cursor method), 112, 114, 119


## Not verified

- Anything over Wi-Fi.
- Battery drain or heat on the tablet.
- Another laptop, tablet, desktop or GPU. These numbers describe this pair only.

## Sources

- [`experiments_and_findings/129_side_by_side_with_the_original.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/129_side_by_side_with_the_original.md)
