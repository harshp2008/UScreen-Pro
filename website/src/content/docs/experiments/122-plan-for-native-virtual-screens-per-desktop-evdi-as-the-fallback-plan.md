---
title: "122 Plan for native virtual screens per desktop, EVDI as the fallback (plan only, nothing..."
sidebar:
  order: 83
  label: "122 Plan for native virtual screens per desktop, EVDI as the"
---

Date: 2026-12-18, 18:45 to 19:05 IST. Branch `feat/tablet-sharpen` (record only).
Host for the parts that can be checked: Ubuntu 24.04, GNOME 46.2 Wayland, Core Ultra 7 155H.

| Field | Value |
| :-- | :-- |
| **ID** | 122 |
| **Date** | 2026-12-18 (as written in the file) |
| **Build** | not recorded |
| **Verdict** | 1. Refresh rate. If Mutter's virtual screen only runs at 60 Hz on 46.2, is 60 Hz with no kernel module better for him than EVDI's 90 Hz? |
| **Raw results** | not recorded |

## What was tested

The ask (18 Dec, 12:35 and 12:39 UTC): move to the desktop's own virtual screen where one exists,
"if you're on Ubuntu, you get a better support. But if you're on another one, then you get mediocre
support"; "EVDI is still the fallback option and will still be updated every now and then... KDE
probably has their own native option... I don't use KDE, and neither can I test it."

### Plain-words summary

Today UScreen makes the tablet screen with **EVDI**, a kernel module that pretends a monitor was
plugged in. Every desktop then treats it like a real monitor, which is why it works everywhere,
but it needs a kernel module (rebuilt on every kernel update, signed for Secure Boot), and on GNOME
it needs `MUTTER_DEBUG_DISABLE_HW_CURSORS=1`, which is what causes the cursor trails.

Most Wayland desktops can now make a screen **themselves** and hand UScreen its picture through
PipeWire or a Wayland protocol. No kernel module, the screen exists only while UScreen is streaming
(so no sign-out to add or remove it), and the cursor can arrive as data instead of being burned in.

Example: on GNOME, UScreen would ask Mutter "make me a 1472x920 screen and give me its frames". The
screen appears in Settings > Displays like a monitor, frames arrive as GPU buffers ready for the
encoder, and when UScreen stops, the screen disappears by itself.

What this does **not** fix: the window-drag lag between screens of different scale (records 117 and
118). That comes from how Mutter picks a window's scale and stays the same with any screen source.

### What each desktop offers (checked against public sources, December 2026)

| Desktop | Native way to make a screen | How frames reach UScreen | Known problems | Verdict |
|---|---|---|---|---|
| GNOME (Mutter 40+, 46.2 here) | `org.gnome.Mutter.ScreenCast` session, `RecordVirtual` (the API gnome-remote-desktop uses for extra screens) | PipeWire stream, dmabuf or memory, cursor as metadata | Cursor artifacts on virtual-monitor casts even in metadata mode (mutter#3105, since GNOME 45); slow updates for apps that redraw rarely on a second virtual screen (mutter#3220); on Ubuntu 26.04 a report of the virtual screen only updating on damage, worked around with the same HW-cursor env var (GNOME Discourse, 2026). GNOME 50 adds preferred scale and fixed modes for virtual monitors (Phoronix, 3 Feb 2026). | First target: he can test it, and it removes the kernel module on his own machine. |
| KDE Plasma 6 | Portal ScreenCast with source type `VIRTUAL` (xdg-desktop-portal-kde) and KWin's own screencast protocol (what krfb-virtualmonitor uses) | PipeWire | Before Plasma 6.8 a virtual monitor could only be negotiated at 1920x1080 (KDE bug 512620, fixed by "screencast: Resizable Virtual Monitors", 29 Jul 2026); several crash and "does not work" reports for krfb-virtualmonitor in older releases (bugs 479558, 470996, 473343). | Native on Plasma 6.8+ only; EVDI below that. Tested only in a VM and by reporters. |
| Sway (wlroots) | `swaymsg create_output` makes a headless output | wlr-screencopy (or the newer image-copy-capture protocol), or xdg-desktop-portal-wlr | Needs the headless backend in wlroots; behaviour differs by version (to check in a nested sway). Pointer cursor handling in screencopy is per-frame overlay or a separate flag. | Second target: a nested sway runs in a window on his laptop, so it can be tested here. |
| Hyprland | `hyprctl output create headless <name>` | screencopy or xdg-desktop-portal-hyprland | Fast-moving project; commands change between releases. | Same backend as sway with a different create command. |
| niri, COSMIC, others | No documented way to make an extra output found (niri discussion 714 asks for it) | n/a | n/a | EVDI. |
| X11 (any desktop) | No general one. Some drivers have VIRTUAL outputs (intel's VirtualHeads), not modesetting on every GPU | XShm/XDamage would be needed | Driver-specific | EVDI stays the X11 path. |

### One interface, picked automatically

The display code already has the right shape: one module per desktop behind one chooser
(`desktop::display::backend()`, see `docs/architecture/platform-modularity-plan.md`). Today every
module assumes EVDI made the screen. The plan adds one layer under it, the **screen source**:

```text
trait ScreenSource {
    fn probe() -> Availability;                       // available, or why not (shown by `uscreen doctor`)
    async fn create(spec: ScreenSpec) -> Result<ScreenHandle>;  // size, refresh, scale, position
    async fn next_frame(&mut self) -> Frame;          // dmabuf or memory, damage rects, cursor data
    async fn resize(&mut self, spec: ScreenSpec);     // tablet rotation, resolution change
    fn output_name(&self) -> String;                  // for input mapping and layout (existing code)
    async fn destroy(self);                           // compositor also removes it if UScreen dies
}
```

Sources: `EvdiSource` (today's code moved behind the trait, no behaviour change), `MutterSource`,
`KwinSource`, `WlrHeadlessSource` (sway and Hyprland differ only in the create command).

Choice at start: a setting `virtual_screen = "auto" | "native" | "evdi"`, default `auto`.
`auto` tries the native source for the detected desktop, checks `probe()` (version, D-Bus name,
command present, a 1-second test stream), and falls back to EVDI with one log line and a note in
`uscreen doctor`. A native source that fails three times in a session switches that session to EVDI.

The encoder, the network side and the Android app do not change: they still get frames of a set
size. The tablet-drawn cursor (record 112/116 work) fits the native sources better, because they
give the cursor as data.

### Test plan

| Desktop | Where | How |
|---|---|---|
| GNOME 46.2 | His laptop, real session | A small standalone probe (outside UScreen) that calls `RecordVirtual`, receives 30 s of frames and logs fps, frame gaps and latency; then the same with UScreen's encoder. Compare with EVDI numbers from records 117 to 119 in Chrome. |
| GNOME, other versions | `gnome-shell --headless --virtual-monitor` in CI, and Fedora/Ubuntu 26.04 VMs | Same probe; checks the damage-only update report on 26.04. |
| sway, Hyprland | Nested sway in a window on his laptop (needs `apt install sway`, his sudo); Hyprland in a VM | `create_output`, capture, destroy; check the output vanishes when UScreen exits. |
| KDE Plasma 6.8+ | VM (KDE neon image in GNOME Boxes or QEMU with virtio-gpu), plus `kwin_wayland --virtual` headless in CI | Same probe; confirm a non-1920x1080 size works; KDE reporters confirm on hardware (KDE Neon is already the best covered desktop in `docs/compatibility.md`). |
| X11 | Unchanged | EVDI regression run only. |

A test passes when: the screen appears and disappears with UScreen, input maps to it, fps under a
Chrome scroll and a window drag is at least the EVDI number, the cursor has no trails, and killing
UScreen with SIGKILL leaves no screen behind.

### Order of work (each step its own branch and record)

1. GNOME probe on his laptop (no UScreen change). Answers the open question below.
2. Put EVDI behind `ScreenSource` (refactor, no behaviour change, full regression).
3. `MutterSource` behind `virtual_screen = "native"`, off by default.
4. `WlrHeadlessSource` with nested sway.
5. `KwinSource`, VM-tested, marked experimental until a KDE user confirms.
6. Turn `auto` on per desktop only after its tests pass.


## Result

### Decisions that are his

1. **Refresh rate.** If Mutter's virtual screen only runs at 60 Hz on 46.2, is 60 Hz with no kernel
   module better for him than EVDI's 90 Hz? Step 1 measures this first.
2. **The cursor env var.** `MUTTER_DEBUG_DISABLE_HW_CURSORS=1` is global and is what EVDI needs.
   With the native source it could go, which ends the cursor trails, but then the EVDI fallback on
   GNOME would show the old cursor problem until he signs out and sets it again. Keep it, or drop it
   once native works?
3. **Default.** Native as the default on GNOME once step 1 and 3 pass, with EVDI one setting away?
   My pick: yes, because it removes the kernel module and the sign-out.
4. **KDE without his testing.** Ship KDE native as "experimental" based on VM tests and reporters,
   or leave KDE on EVDI until someone with KDE confirms? My pick: experimental, off by default.

### Sources

- Mutter virtual screens issue and MR: https://gitlab.gnome.org/GNOME/mutter/-/issues/471, https://gitlab.gnome.org/GNOME/mutter/-/merge_requests/1909
- Cursor artifacts on virtual monitors: https://gitlab.gnome.org/GNOME/mutter/-/issues/3105
- Second screen slow updates: https://gitlab.gnome.org/GNOME/mutter/-/issues/3220
- GNOME 50 virtual monitor changes: https://phoronix.com/news/gnome-50-remote-desktop-hidpi
- Ubuntu 26.04 damage-only report: https://discourse.gnome.org/t/ubuntu-26-04-virtual-desktops-no-longer-update-wthout-damage/34987
- KDE virtual monitor size fix: https://bugs.kde.org/show_bug.cgi?id=512620
- krfb-virtualmonitor crashes: https://bugs.kde.org/show_bug.cgi?id=479558, https://bugs.kde.org/show_bug.cgi?id=470996
- niri has no extra outputs yet: https://github.com/niri-wm/niri/discussions/714
- sway and Hyprland headless outputs used as extra screens: https://github.com/odincat/sway-vdctl, https://github.com/Zellington3/Ghost-Monitor-Wayvnc-Hyprland


## Not verified

The write-up lists nothing as not verified. That is not a claim that everything was.

## Sources

- [`experiments_and_findings/122_native_virtual_screen_backends_plan.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/122_native_virtual_screen_backends_plan.md)
