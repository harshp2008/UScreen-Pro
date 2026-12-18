---
title: "118 Which tablet setting stops the drag stutter (scale and resolution tests)"
sidebar:
  order: 79
  label: "118 Which tablet setting stops the drag stutter (scale and r"
---

Date: 18 December 2026, 17:20 to 17:52 IST. Machine: Main laptop (HP Laptop 15, Intel Core Ultra 7
155H, GNOME 46.2 Wayland, AC power, power profile Performance); tablet SM-X616B on USB as DVI-I-1
(EVDI), normally 2560x1600 at 90 Hz, scale 1.7486 (logical 1464x915 at 1920,81, right of the
1920x1080 laptop screen at scale 1). Code: `fix/r116-cursor-wiggle` (record 116 build). No UScreen
code was changed. The UScreen config was changed for one test (D) and restored from the backup.
GNOME Shell stayed PID 6613 through three UScreen restarts.

| Field | Value |
| :-- | :-- |
| **ID** | 118 |
| **Date** | not recorded |
| **Build** | not recorded |
| **Verdict** | not recorded |
| **Raw results** | Kept in the repository under `experiments_and_findings/118_tools/`; not published. |

## What was tested

Follows record 117, which found the cause: GNOME gives a window the highest scale of any screen
its frame touches, so a window touching the 1.75x tablet is redrawn at 1.75x at once.

### What the owner asked (18 Dec, 17:24 to 17:43 IST)

1. "Any way to minimize or resolve this issue?" He was away, so the drags were done by a virtual
   mouse, not by hand.
2. His idea: keep the 175 % size but have the tablet run at fewer pixels, so there is less to
   redraw ("we may not need it to be that smooth").
3. Is it the CPU or the GPU? Could it redraw only the changed pixels, or draw at a lower
   resolution while moving and sharpen afterwards?
4. Will USB 3.0 fix it? Is it fixed in a newer Ubuntu? How do Windows and macOS do it? Is there
   any app or GitHub project that fixes it?
5. He ruled out running Chrome as an X11 app (no touch scroll or pinch zoom), so that test was
   dropped.

### Short answer

- **His idea works best.** Running the tablet at 1472x920 at scale 1 (the same logical size as
  175 %, so text and windows look the same size) removed the spike completely: the GNOME Shell
  main thread peaked at 29 % during the drag onto the tablet, against 94 % at his normal 175 %, and
  the tablet's frame rate never dropped below its idle rate. The cost is that the tablet shows a
  1472x920 picture stretched onto its 2560x1600 panel, so it looks softer. Softness was not
  checked by eye (he was away).
- **Matching scales helps but less.** Both screens at 1.25x cut the peak to about 56 %. It changes
  the laptop's size, which he did not want.
- **Only lowering the tablet scale does not help.** Tablet at 1.25x with the laptop at 1x still
  peaked at 90 %.
- **It is the CPU, one core at a time.** During the spike GNOME's main thread ran at 83 to 91 % of
  one core and Chrome's GPU process's busiest thread at 48 to 63 %. The integrated GPU was mostly
  idle: GNOME's GPU work 24 to 31 %, Chrome's 8 to 16 %.
- **USB 3.0 will not fix it.** The stutter is the redraw on the laptop; the cable carries the same
  frames either way.
- **A newer Ubuntu will not fix it.** The rule is the same in GNOME's current source (below).

### Method

Each configuration ran the same script (`118_tools/run3.sh`):

1. Set the screen layout and scales with GNOME's temporary display call (`ApplyMonitorsConfig`,
   method 1: nothing is written to `monitors.xml`, GNOME reverts on its own if not confirmed).
2. Put the Chrome window (Shell Shockers, a WebGL game, 810x700, the smallest Chrome allows) at
   the laptop's top-left.
3. Start the per-thread sampler (`fine.py`, 150 s) and run three rounds of `vdrag3.py`: a virtual
   absolute-pointer device moves the pointer laptop to tablet and back (pointer only), then
   Super+drags the window laptop to tablet (L2T) and back (T2L).
4. Save the GNOME journal and the layout. `phase3.py` takes the peak for each phase.

Columns: **shell** = GNOME Shell main thread peak (% of one core); **chrome** = Chrome GPU process
peak; **busy** = seconds the shell main thread was above 90 %; **wr_min** = lowest frames per
second UScreen wrote to the tablet in that phase (the idle rate is about 130).


## Result

### Measurements (average of three rounds)

| Config | Laptop | Tablet | L2T shell | L2T chrome | L2T busy s | L2T wr_min | T2L shell | T2L wr_min |
|---|---|---|---|---|---|---|---|---|
| A, his normal | 1x | 2560x1600 at 1.75x | 94 | 97 | 1.3 | 52 | 91 | 49 |
| A2, repeat of A | 1x | 2560x1600 at 1.75x | 92 | 95 | 2.0 | 49 | 77 | 60 |
| B | 1x | 2560x1600 at 1.25x | 90 | 87 | 1.0 | 50 | 88 | 46 |
| C, matched | 1.25x | 2560x1600 at 1.25x | 56 | 36 | 0.3 | 111 | 44 | 116 |
| D, his idea | 1x | 1472x920 at 1x | 29 | 22 | 0 | 133 | 28 | 132 |

Pointer-only moves (no window) stayed at shell 20 to 35 %, chrome 17 to 32 % in every
configuration, so the spike is the window's redraw, not the pointer.

In A the drag back (T2L) also spikes in this test. On his screen that hitch lands while the window
is already on the laptop, which the GPU drives directly, so he sees it as a small dip (record 117).

D also moves about 3 times fewer pixels per tablet frame (1472x920 = 1.35 million against
2560x1600 = 4.1 million), so UScreen's copy and encode work drops too, which should help the heat
problem from record 117. Heat was not measured in this record.

### CPU or GPU (A2, 20 samples a second, `gpuprobe.py`)

GPU time is read from `/proc/<pid>/fdinfo` (i915 render engine nanoseconds), CPU per thread from
`/proc/<pid>/task`.

| Phase (three rounds) | Shell GPU % | Chrome GPU % | Shell main % | Shell other threads % | Chrome busiest thread % |
|---|---|---|---|---|---|
| Pointer only | 3 to 15 | 5 to 24 | 19 to 41 | 8 to 11 | 13 to 27 |
| L2T drag | 24 to 31 | 8 to 16 | 83 to 91 | 11 to 14 | 48 to 63 |
| T2L drag | 38 to 53 | 12 to 27 | 57 to 98 | 14 to 17 | 25 to 55 |

So the limit is single-threaded CPU work in GNOME's compositor and in Chrome's GPU process (making
new buffers at the new scale and importing them), not the graphics chip.

### Source check: is it fixed in newer GNOME?

- GNOME mutter 46.2 (Ubuntu 24.04) and mutter `main` (December 2026) both pick a window's scale
  with `meta_monitor_manager_get_highest_scale_monitor_from_rect()` in `src/core/window.c`: the
  highest scale of any monitor the window's frame rectangle touches. Copies of `window.c`,
  `meta-wayland-surface.c` and `meta-wayland-fractional-scale.c` from both versions were read
  (fetched from gitlab.gnome.org on the laptop, kept in `~/.local/share/uscreen-research/117/mutter-src/`).
  Ubuntu 26.04 ships a later GNOME with the same rule.
- Windows uses the DPI of "the display that the application window is primarily located on"
  (Microsoft's high-DPI desktop application documentation), so a window switches only when most of
  it has crossed. That is why the same drag feels smoother there. macOS was not checked.
- No GNOME extension, app or GitHub project was found that changes this rule; it lives inside the
  compositor. Upstream report: mutter issue 1986.

### Options

1. **Tablet at 1472x920, scale 1 (D).** No spike, same size as now, less work for UScreen. Softer
   picture on the tablet. Pick.
2. **Both screens at 1.25x (C).** Spike cut by about 40 %, sharp tablet, but the laptop gets bigger
   text and less room.
3. **Keep 175 % (A).** Sharpest, stutters on every drag onto the tablet.
4. **Change GNOME's rule** (switch scale when most of the window has crossed, like Windows). About
   one function in mutter, but it means running a patched compositor. That is his separate
   compositor project; nothing was started.

Not possible from UScreen: redrawing only the changed pixels, or drawing low-resolution while
moving, happen inside Chrome and GNOME. UScreen only receives the finished frames. The lever
UScreen has is the tablet's resolution, which is what D uses.

### How D was set up (and how to switch to it)

1. Back up `~/.config/uscreen/config.toml`.
2. In it set `auto_resolution = false`, and set `width = 1472`, `height = 920` both at the top and
   in the `[tablets.<tablet serial>]` section (the tablet section overrides the top one; setting only
   the top one did not work).
3. `systemctl --user restart uscreen` (wait at least 8 s between removing and re-adding the display;
   the guard handles it).
4. Set the tablet's scale to 100 % in Settings > Displays (the test used the temporary display call
   instead; Settings makes it stick).

The config used is saved as `~/.local/share/uscreen-research/117/config-during-D-1472.toml`.

### How to undo

Everything in this record has been undone already: after test D the backup config was copied back,
UScreen restarted, and the tablet set back to 2560x1600 at 1.75x at (1920,81); the last run (A2,
17:48) was already on his normal setup. Checked at 17:52:
the config file's content equals the backup (same keys and values; UScreen rewrites the order of
sections when it starts), and the layout reads eDP-1 1x at 0,0, DVI-I-1 2560x1600 at 1.7486 at
1920,81. Chrome was put back maximized on the tablet.

Backup: `~/.local/share/uscreen-backups/2026-12-18-1720-before-scale-test/` (`config.toml`,
`monitors.xml`). To restore by hand: copy `config.toml` from there to `~/.config/uscreen/`, run
`systemctl --user restart uscreen`, and set the tablet to 175 % in Settings > Displays.

### Tools (copies in `118_tools/`)

- `layout.py LSCALE TSCALE` or `layout.py show`: temporary layout, laptop at 0,0, tablet to its right.
- `setscale.py`: sets only the tablet's scale, temporarily.
- `vdrag3.py label rounds W H lapx lapy tabx taby`: virtual-pointer glides and Super+drags.
- `run3.sh LABEL LS TS LAPX LAPY TABX TABY`: one full run (layout, window, sampler, drags, journal).
- `fine.py`: per-thread CPU sampler; finds the helper with `pgrep -x evdi_helper`.
- `phase3.py LABEL`: peaks per phase. Its "grabs" column is based on screen content and is noisy;
  use shell, chrome and wr_min.
- `gpuprobe.py` and `gpuphase.py LABEL CSV`: GPU-engine time and thread CPU at 20 Hz.

### Bugs and surprises

- The first D run crashed `fine.py`: the helper's PID changed when UScreen restarted. Fixed by
  looking it up each run.
- Setting the resolution only at the top of `config.toml` did nothing; the tablet section wins.
- UScreen logs "Config written: fps = 60 (was 90)" when it starts, but the file's fps value does
  not change; only the order of sections does. Not investigated.
- A wait loop that used `pgrep -f` matched its own command line and never ended; use `pgrep -x`.

### What was not done

- Softness of D was not judged by eye, and no heat numbers were taken for D.
- No X11 Chrome test (ruled out by the owner).
- No change to the laptop's scale beyond the temporary test C, no GNOME build.


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/118_drag_lag_scale_and_resolution_tests.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/118_drag_lag_scale_and_resolution_tests.md)
