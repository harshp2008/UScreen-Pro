---
title: "132 An independent UI/UX audit of the tablet apps"
sidebar:
  order: 91
  label: "132 An independent UI/UX audit of the tablet apps"
---

**Date**: 2026-12-25, 07:32 to 08:20 IST
**Branch**: `docs/ux-audit-2026-12-24-devices`, from `origin/main` 47014e9
**Verdict**: 25 findings in UScreen Pro (5 broken), 16 in clipsync (4 broken), 12 in the Gateway app (1 broken). No product code was changed.

| Field | Value |
| :-- | :-- |
| **ID** | 132 |
| **Date** | 2026-12-25, 2026-12-24 (as written in the file) |
| **Build** | not recorded |
| **Verdict** | 25 findings in UScreen Pro (5 broken), 16 in clipsync (4 broken), 12 in the Gateway app (1 broken). |
| **Raw results** | not recorded |

## What was tested

### Machine

Main laptop, hostname `user`: HP laptop, Intel Core Ultra 7 155H (22 threads), 22 GiB RAM, Ubuntu 24.04.5 LTS,
GNOME Shell 46.0 on Wayland, kernel 7.0.0-56-generic. Tablet: Samsung SM-X616B (Android 16, API 36), USB.

Tools: Android emulator (system image `android-36;default;x86_64`, 2560x1600, density 340), Node 24, Google Chrome
headless over the DevTools protocol, the Vite dev server with the GUI's mock backend, Python 3.12 with Pillow.

### How the audit was run

- The tablet was in use as a live second screen with windows on it, so nothing on it was changed: no app switch,
  rotation, font size, dark mode or disconnect. Each of those would have removed or reshaped the virtual screen
  and moved the windows on it. It was only read (package list, versions, APK copies, a screenshot later deleted).
- The three installed APKs were copied off the tablet and run in a headless emulator with fresh data. The emulator
  and its adb server live in their own network namespace, so the running UScreen daemon cannot see it (and could
  not take it for a second tablet) and the apps cannot reach any real computer or clipboard group.
- Stand-ins inside that namespace: a fake UScreen computer (video and control sockets), and a fake sudo broker for
  the Gateway app. Neither runs anything.
- The laptop settings window ran in headless Chrome against the mock backend. The tray menu was read from the code.
- clipsync marks its main screen secure, so it was captured through the emulator's console.


## Result

### Results

| Project | Broken | Confusing | Ugly | Polish | Report |
|---|---|---|---|---|---|
| UScreen Pro (tablet app, settings window, tray) | 5 | 11 | 4 | 5 | [docs/ux-audit-2026-12-24-devices.md](https://github.com/harshp2008/UScreen-Pro/blob/main/docs/ux-audit-2026-12-24-devices.md) |
| clipsync (Android) | 4 | 5 | 4 | 3 | `docs/ux-audit-2026-12-24-devices.md` in clipsync-lab |
| Gateway (Android) | 1 | 6 | 2 | 3 | `docs/ux-audit-2026-12-24-devices.md` in mcp-gateway |

Draft pull requests: UScreen-Pro 15, clipsync-lab 1, mcp-gateway 26.

No test suite was run: no product code changed. The website builds (195 pages, from a copy outside the repo); its one check failure is the Rust API link, which needs `cargo doc` first, as CI does. No timing was measured. Contrast ratios are computed from the theme colours.

### Choices, and how to undo them

- Audited copies of the installed APKs in an emulator instead of driving the real tablet. Nothing to undo. The
  real-tablet checks are listed as not done.
- Screenshots in the repositories show made-up data only. Undo: delete `docs/assets/ux-audit-2026-12-24-devices/`.
- One screenshot of the real tablet showed private windows; it was deleted and never committed.
- PRs are drafts, as the queue item asked. Undo: close the PR and delete the branch.

### Slips

- In the emulator, turning USB debugging off cut the emulator's own debug link. It was restarted with a wiped disk.

### Revert

`git revert` this branch's commits, or close the pull request. The sandbox `/tmp/w11c-sandbox.bpAMEA` is deleted at
the end of the run.

### Done / To do / Bugs



### Done

- Three audits, one per repository.

### To do

- Fix the broken findings, behaviour first.
- The real-tablet and phone checks above.

### Bugs

- In each audit file. None fixed here.
- The running UScreen daemon had 20 `adb connect` processes waiting on one saved tablet address that no longer
  answers. It starts another about every 6 seconds; each lasts more than 2 minutes.

### NEEDS_HARSH

- Nothing blocks. Worth a look soon: the Gateway card approves a command it shows only in part; clipsync switches a
  new install to Shizuku mode; the daemon's `adb connect` pile-up.


## Not verified

On the real tablet: rotation while streaming, cable pull and reconnect, S Pen, theme switching. On the phone (it is
on the old laptop): all three apps at phone width. In the emulator: immersive mode, the lock pill, the consent
notification, a completed clipsync join, the Gateway app's updates, bypass and fingerprint approval.

## Sources

- [`experiments_and_findings/132_ux_audit_tablet_apps.md`](https://github.com/harshp2008/UScreen-Pro/blob/main/experiments_and_findings/132_ux_audit_tablet_apps.md)
