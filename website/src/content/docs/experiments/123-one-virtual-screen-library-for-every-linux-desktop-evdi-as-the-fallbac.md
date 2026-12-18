---
title: "123 One virtual-screen library for every Linux desktop, EVDI as the fallback (research and..."
sidebar:
  order: 84
  label: "123 One virtual-screen library for every Linux desktop, EVDI"
---

Date: 2026-12-18, 19:10 to 19:45 IST. Branch `research/virtual-screen-backends` (record only, off
`feat/tablet-sharpen` 1c4d415). Builds on record 122 (desktop table, first trait sketch, test plan) and on
`research/compositor-patches` record 119 (GNOME 46.2 source facts). Nothing installed, no code changed.
Host checked read-only: Ubuntu 24.04, GNOME Shell 46.0, mutter 46.2-1ubuntu0.24.04.18, xdg-desktop-portal
1.18.4, xdg-desktop-portal-gnome 46.2, PipeWire 1.0.5, Mutter ScreenCast API version 4, kernel 7.0.0-44.

| Field | Value |
| :-- | :-- |
| **ID** | 123 |
| **Date** | 2026-12-18 (as written in the file) |
| **Build** | not recorded |
| **Verdict** | no reusable library exists, so build a small standalone one (MIT, its own repo), GNOME backend |
| **Raw results** | not recorded |

## What was tested

The ask (18 Dec, 13:57 and 14:01 UTC): research what each desktop offers natively, how UScreen's code works
today and how to abstract it; check whether a library for this already exists; if we build it, make it its
own project "so that you have the same set of helper functions that you call ... for each environment, it
calls its native tooling if you have implemented it ... if you haven't implemented it, then it doesn't do
anything. It just goes to EVDI".

Verdict: no reusable library exists, so build a small standalone one (MIT, its own repo), GNOME backend
first, and keep UScreen's tuned EVDI helper as the fallback inside UScreen until the library is proven.

### Plain-words summary

Two other apps already do "native screen per desktop, EVDI where there is none": **orbiscreen** and
**moreland**. Both are tablet-second-screen apps like UScreen, and both keep that code inside their own app,
not as a library anyone can call. Nobody ships the library he described. So we write it.

Example of what UScreen's code would look like after the change:

```rust
let screen = vscreen::open(ScreenSpec { width: 1472, height: 920, refresh_hz: 60, scale: 1.0 }, Choice::Auto).await;
match screen {
    Ok(s) => stream(s),                           // GNOME, KDE 6.8+, Sway, Hyprland, labwc: no kernel module
    Err(vscreen::Error::NotSupported(why)) => {   // COSMIC, niri, X11, or a GNOME too old
        log::info!("native screen unavailable ({why}), using EVDI");
        start_evdi_helper()                       // today's path, unchanged
    }
}
```

### How UScreen works today (where EVDI is tangled in)

- The **C helper** `host/evdi/evdi_helper.c` does both jobs: it makes the screen (libevdi, generated EDID,
  capped at 90 Hz) and captures it (`update_ready`, up to 64 damage rects, BGRA to NV12 into the per-tablet
  FIFO, or VAAPI encode in the helper with `USCREEN_HELPER_ENCODE=1`). It talks to Rust over stdout:
  `EVDI_CONNECTED cardN`, `MODE_CHANGED w h refresh`, `CURSOR_SET ...`, `CURSOR_MOVE ...`.
- Rust only spawns and supervises it: `capture/helper.rs` (`start_helper`, the
  `MUTTER_DEBUG_DISABLE_HW_CURSORS` check), `capture/supervisor.rs`, `capture/spawn.rs` (encoder reads the
  FIFO), `capture/display.rs`, `display/vdisplay.rs` (EVDI cards and connectors from sysfs).
- The desktop layer only places the screen: `desktop/display.rs` (`DisplayBackend` Hyprland, Cosmic, Gnome,
  X11, Kde), `desktop/kde/display.rs` (kscreen-doctor by EVDI connector name), `desktop/gnome/display.rs`
  (gsettings/EDID mapping via Mutter `GetCurrentState`).
- EVDI identity leaks outside capture: `input/mapping.rs` (finds the tablet's output by EVDI connector),
  `daemon/session/extra.rs` (one EVDI card per tablet), `daemon/session/monitor.rs` (pkill/SIGSTOP of
  `evdi_helper`), `cli/doctor/display.rs`, `scripts/lib/evdi.sh` and packaging.
- `docs/architecture/platform-modularity-plan.md` section 6 already says the helper contract (NV12 into the
  FIFO, same CLI and signals) is neutral, so a second capture source can slot in behind it.

What has to change in UScreen, whatever the library looks like: every place that asks "which EVDI connector
is the tablet" must instead ask the screen source for its **output name** (for example `Meta-0` on GNOME,
`Virtual-UScreen` on KDE, `HEADLESS-1` on Sway). That is mapping, doctor, sessions and placement.

### What each desktop offers (by desktop, not distro)

| Desktop | Make the screen | Capture | Cursor as data | Damage | Refresh | Prompt / permission | Minimum |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| GNOME | Mutter D-Bus `ScreenCast.RecordVirtual` (or portal `VIRTUAL`) | PipeWire, DMA-BUF | yes, cursor metadata + cursor-only frames | yes, `SPA_META_VideoDamage` | from the PipeWire format; fixed modes and preferred scale only in GNOME 50 | none on the private D-Bus API today (any session process may call it); portal shows a dialog once, then a restore token | mutter 40 (2021); his 46.2 has API v4 |
| KDE Plasma | portal `VIRTUAL` (xdg-desktop-portal-kde), or KWin `zkde_screencast_unstable_v1.stream_virtual_output` | PipeWire | yes (metadata mode 4) | yes | any size from 6.8 (KDE bugs 512620, 485850 fixed in 6.8); 1920x1080 only before | portal dialog once, then restore token; zkde protocol says regular clients must not use it | Plasma 6.8 for sizes; zkde v2+ for virtual output |
| Sway | `swaymsg create_output` (headless) | wlr-screencopy or ext-image-copy-capture-v1 | ext-image-copy-capture has cursor sessions | screencopy damage | output mode you set | none | any modern sway |
| Hyprland | `hyprctl output create headless <name>` | ext-image-copy-capture-v1 (DMA-BUF) or hyprland-toplevel/screencopy | ext capture cursor session | yes | set with `monitor=` rule | Hyprland permission system can gate screencopy (wiki from 0.49) | any 0.4x+ |
| labwc | action `VirtualOutputAdd` / `VirtualOutputRemove` | wlr-screencopy / ext-image-copy-capture | as wlroots | yes | mode you set | none | labwc 0.20 manpage documents it |
| Wayfire | not confirmed (IPC exists, headless command not verified) | wlroots screencopy | as wlroots | yes | ? | ? | treat as unsupported |
| river, other wlroots | no documented command | screencopy works | | | | | EVDI |
| niri | not merged; prototype `niri msg action create-virtual-output` in discussion 3101 (Dec 2025, active Jun 2026) | screencopy | | | maintainer wants a fixed synthetic refresh | | EVDI until merged |
| COSMIC | nothing found (no virtual output in cosmic-comp; open idea pop-os/cosmic-epoch#99) | | | | | | EVDI |
| X11 (XFCE, MATE, Cinnamon, LXQt) | no compositor API; xrandr `--setmonitor` only splits a real screen | XShm/XDamage | XFixes | XDamage | | none | EVDI |

Portal `VIRTUAL` is the only thing that already works across more than one desktop (GNOME and KDE). The
wlroots and Hyprland portals document monitor and window sources, not virtual ones, so on those desktops the
library creates the output itself and captures it.

### Does this already exist?

| Project | What it covers | State | Use, fork or build |
| :-- | :-- | :-- | :-- |
| orbiscreen (shadow-x78) | Tablet second screen. GNOME portal virtual (46+) or EVDI, KDE portal/zkde, Sway/Hyprland headless via IPC, X11 and COSMIC via EVDI. Rust workspace with `orbiscreen-display` and `-capture` crates | GPL-3.0, 54 stars, 450 commits, crates not published | Read it for ideas only. Its code can't go into MIT UScreen. It is also a direct competitor |
| moreland (adiimanav) | Tablet second screen over USB. Hyprland (IPC + ext-image-copy-capture, DMA-BUF), KDE 6.7 (zkde + PipeWire), labwc (you make the output). No GNOME, no X11 | Apache-2.0, about 39 stars, 97 commits | Can borrow small pieces with credit. Not a library |
| Sunshine | May 2026 added portal, PipeWire and KWin direct capture. Does not create virtual screens on Linux; people add per-desktop scripts (sunshine-virtual-display, sunshine-kde/hyprland-virtual-display) | very active | Not usable for creation |
| ashpd (Rust), libportal (C) | Portal ScreenCast with `SourceType::VIRTUAL`, cursor modes, restore tokens | maintained (ashpd 0.13.10) | Use as a dependency for the portal backend |
| `evdi` crate (lib.rs) | Rust bindings for libevdi | exists | Possible later, if EVDI moves into the library |
| sway-vdctl, Ghost-Monitor, krfb-virtualmonitor | one-desktop scripts and tools | krfb-virtualmonitor crashes on KWin 6.7.0 (KDE bug 521662) | No |

### Design: a standalone library (working name `vscreen`)

Own repo, MIT like UScreen, a Rust crate first (a C API can come later if other apps ask). It owns only:
make the screen, get frames with damage, get the cursor as data, report the output name, resize, remove.
It does not encode, stream or handle input. That keeps it useful to other apps.

```rust
pub struct ScreenSpec { pub width: u32, pub height: u32, pub refresh_hz: u32, pub scale: f64, pub name: String }
pub enum Backend { Mutter, PortalVirtual, KwinDirect, Sway, Hyprland, Labwc, Evdi }
pub enum Support { Yes { version: String }, No { reason: String }, NeedsSetup { what: String } }

pub fn probe() -> Vec<(Backend, Support)>;               // fast, no screen made, no dialog
pub async fn open(spec: ScreenSpec, choice: Choice) -> Result<VirtualScreen, Error>; // Choice::Auto or Only(Backend)

impl VirtualScreen {
    pub fn backend(&self) -> Backend;
    pub fn output_name(&self) -> &str;                   // replaces the EVDI connector name in UScreen
    pub async fn next_frame(&mut self) -> Frame;         // DmaBuf or Shm, format, damage rects, Option<CursorUpdate>
    pub async fn resize(&mut self, spec: ScreenSpec) -> Result<(), Error>;
    pub async fn close(self);                            // the screen disappears
}
```

- `Choice::Auto` tries backends in order for the running desktop and returns `Error::NotSupported` with a
  reason when none fits. It never silently falls back, so the caller decides (UScreen picks EVDI).
- Detection uses one function, not UScreen's three detectors: `XDG_CURRENT_DESKTOP`, then the compositor's
  own socket (`HYPRLAND_INSTANCE_SIGNATURE`, `SWAYSOCK`, `LABWC_PID`), then D-Bus names
  (`org.gnome.Mutter.ScreenCast`, `org.kde.KWin`), then portal `AvailableSourceTypes` includes `VIRTUAL`.
- `CursorUpdate` carries the same fields UScreen's `net/cursor.rs` already sends to the tablet (shape as
  ARGB with hotspot, position), so the tablet-drawn cursor from record 107 works on every backend and GNOME
  no longer needs `MUTTER_DEBUG_DISABLE_HW_CURSORS`.
- wlroots backends share one capture module (ext-image-copy-capture-v1, fall back to wlr-screencopy) and
  differ only in the one command that creates the output.

How UScreen calls it, in two steps so nothing tuned is lost:

1. A new `vscreen-helper` binary (or a feature in the daemon) that speaks the same contract as
   `evdi_helper`: NV12 into the FIFO and the same stdout lines, with `SCREEN_READY <backend> <output-name>`
   next to `EVDI_CONNECTED`. The encoder, supervisor and network code don't change. Frames are copied to
   NV12 on the CPU at first.
2. Later, pass DMA-BUF frames straight to the in-process VAAPI encoder (zero copy), which EVDI can't do on
   GNOME today (records 56 and 115: Mutter falls back to a CPU copy for EVDI).

Setting: `virtual_screen = "auto" | "native" | "evdi"` (from record 122). Default stays `"evdi"` until he
has used GNOME native for a while, then `"auto"`.

### Order of work

1. Library skeleton, `probe()`, Mutter backend (RecordVirtual, PipeWire, cursor metadata). Test on his
   laptop. EVDI stays in UScreen.
2. UScreen: `vscreen-helper` behind the setting; replace EVDI connector identity with `output_name()` in
   mapping, doctor, sessions and placement.
3. KDE through portal `VIRTUAL` (Plasma 6.8+); `KwinDirect` only as an opt-in.
4. wlroots shared capture, then Sway and labwc creation.
5. Hyprland (plus a note on its screencopy permission).
6. niri when its virtual output merges; COSMIC when it has one. EVDI covers both meanwhile.
7. Maybe later: move EVDI into the library as one more backend, if the tuned helper can be kept.

### Testing desktops he can't run

Every backend gets the same conformance test: open 1280x800, receive 30 frames, resize to 1472x920, read
the cursor, close, check the output is gone. It runs in CI containers, not on his laptop:

- GNOME: `gnome-shell --headless --virtual-monitor 1280x800` (or mutter's own headless test setup).
- KDE: `kwin_wayland --virtual` with the portal started inside the session.
- Sway: `WLR_BACKENDS=headless sway`; labwc the same way; Hyprland headless in a container.
- Anything that fails in CI is marked experimental in `probe()` until a real user confirms it.

On his laptop only GNOME is tested for real. Nested sway or a KDE VM (record 122) are optional and need
installs, so only on his yes.


## Result

### Decisions for him

1. **Separate library, MIT, own repo, working name `vscreen`.** Example: a Sunshine user on Hyprland could
   call `vscreen::open(...)` and get a headless screen with frames, without any UScreen code. Pick: yes.
   He may want a different name.
2. **Where EVDI lives at first.** Option A: the library only does native screens and says "not supported";
   UScreen keeps its tuned `evdi_helper` (90 Hz, in-helper VAAPI). Option B: move EVDI into the library now.
   Example: with A, a COSMIC user sees exactly today's EVDI behaviour, no regression. Pick: A.
3. **KDE path.** Portal shows a "share screen" dialog the first time, then remembers it. KWin direct shows
   nothing but KDE says regular apps must not use it, and krfb's use of it broke on KWin 6.7.0. Pick: portal.
4. Still open from record 122: 60 Hz native on GNOME 46 against 90 Hz EVDI.

### Sources

- https://github.com/shadow-x78/orbiscreen
- https://github.com/adiimanav/moreland
- https://www.gamingonlinux.com/2026/05/sunshine-game-streaming-tool-adds-vulkan-encoding-plus-xdg-pipewire-and-kwin-direct-screencast-capture
- https://docs.rs/crate/ashpd/latest/source/src/desktop/screencast.rs
- https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.impl.portal.ScreenCast.html
- https://bugs.kde.org/show_bug.cgi?id=512620
- https://bugs.kde.org/show_bug.cgi?id=485850
- https://bugs.kde.org/show_bug.cgi?id=521662
- https://github.com/niri-wm/niri/discussions/3101
- https://github.com/niri-wm/niri/discussions/714
- https://github.com/jhonsnake/sunshine-kde-virtual-display
- https://github.com/jhonsnake/sunshine-hyprland-virtual-display
- https://github.com/ImStillBlue/sunshine-virtual-display
- https://github.com/pavlobu/deskreen/discussions/86
- https://lib.rs/crates/evdi
- https://www.mankier.com/5/xdg-desktop-portal-wlr
- UScreen files listed above, read on `feat/tablet-sharpen` 1c4d415.


## Not verified

- Wayfire headless output command; Hyprland permission defaults (wiki page unreadable here); whether
  xdg-desktop-portal-wlr or -hyprland will ever accept `VIRTUAL`.
- orbiscreen's and moreland's code was not read, only their READMEs (stored copies from Oct and Nov 2026).
- No backend was run. GNOME RecordVirtual on his 46.2 is the first thing to try.

## Sources

- [`experiments_and_findings/123_virtual_screen_library_research.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/123_virtual_screen_library_research.md)
